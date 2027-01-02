//! Apple silicon GPU telemetry without root (GPU-2, decision
//! D-4): the GPU as a whole from `macmon pipe`; GPU memory allocated
//! and the GPU time of each Metal client from `ioreg`, read before
//! and after the macmon sample; the GPU's memory limit from Metal
//! (`recommendedMaxWorkingSetSize`). The GPU shares the Mac's RAM.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use serde_json::Value;

use crate::nvidia::run;
use crate::types::{Gpu, GpuFacts, GpuProcess};

/// Where macmon is looked for, in order: launchd and systemd give
/// services no Homebrew `PATH`.
pub const MACMON: [&str; 3] = [
    "/opt/homebrew/bin/macmon",
    "/usr/local/bin/macmon",
    "macmon",
];
/// The registry tool, part of macOS.
const IOREG: &str = "/usr/sbin/ioreg";
/// The process lister, part of macOS.
const PS: &str = "/bin/ps";
/// The GPU with its statistics, and its clients with their GPU time.
const IOREG_ARGS: [&str; 6] = ["-l", "-r", "-c", "IOAccelerator", "-d", "2"];

/// Per process: name, as the registry gives it (16 characters at
/// most), and nanoseconds of GPU time so far.
pub type Clients = BTreeMap<u32, (String, u64)>;

/// What one `ioreg` read gives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry {
    /// The GPU's clients, by process id.
    pub clients: Clients,
    /// Bytes of system memory allocated to the GPU ("Alloc system
    /// memory"): a loaded model counts even while idle.
    pub memory_used: Option<u64>,
}

/// This Mac's GPU now. Blocking, about one second (macmon's
/// sample, with `--soc-info` for the chip name). A Mac without
/// macmon has no telemetry and says why. The registry cuts names
/// at 16 characters; `ps` has the whole program, and the arguments
/// that name a model.
pub fn collect() -> GpuFacts {
    let read = || run(Path::new(IOREG), &IOREG_ARGS).map(|text| parse_ioreg(&text));
    let before = read();
    let start = Instant::now();
    let mut tried = Vec::new();
    let args = ["pipe", "-s", "1", "--soc-info"];
    let sample = MACMON
        .iter()
        .find_map(|p| run(Path::new(p), &args).map_err(|e| tried.push(e)).ok());
    let elapsed = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let after = read();
    let Some(sample) = sample else {
        let why = format!(
            "no macmon to read the Apple silicon GPU (brew install macmon): {}",
            tried.join("; ")
        );
        return GpuFacts {
            unavailable: Some(why),
            ..GpuFacts::default()
        };
    };
    let source = Some("macmon".to_string());
    let mut facts = GpuFacts {
        source,
        ..GpuFacts::default()
    };
    let mut gpu = match parse_macmon(&sample) {
        Ok(gpu) => gpu,
        Err(why) => {
            facts.problems.push(why);
            return facts;
        }
    };
    fill(&mut gpu, before, after, elapsed, &mut facts.problems);
    facts.gpus.push(gpu);
    facts
}

/// Fill in what macmon does not give: memory allocated (registry),
/// the memory limit Metal recommends for the GPU (its share of
/// RAM), and the processes busy between the two registry reads.
/// What cannot be had is flagged; a failed read is a problem.
fn fill(
    gpu: &mut Gpu,
    before: Result<Registry, String>,
    after: Result<Registry, String>,
    elapsed: u64,
    problems: &mut Vec<String>,
) {
    #[cfg(target_os = "macos")]
    let limit = {
        use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};
        MTLCreateSystemDefaultDevice().map(|device| device.recommendedMaxWorkingSetSize())
    };
    #[cfg(not(target_os = "macos"))]
    let limit = None;
    gpu.memory_total_bytes = limit;
    match (before, after) {
        (Ok(before), Ok(after)) => {
            gpu.memory_used_bytes = after.memory_used;
            gpu.processes = busy(&before.clients, &after.clients, elapsed);
            for process in &mut gpu.processes {
                let pid = process.pid.to_string();
                let ps = |f: &str| run(Path::new(PS), &["-o", f, "-p", &pid]).unwrap_or_default();
                let comm = ps("comm=");
                let base = comm.trim().rsplit('/').next().filter(|b| !b.is_empty());
                process.name = base.map_or(process.name.clone(), str::to_string);
                process.model = GpuProcess::model_from_args(ps("args=").trim());
            }
        }
        (Err(why), _) | (_, Err(why)) => {
            gpu.unsupported.push("processes".to_string());
            problems.push(why);
        }
    }
    for (field, value) in [
        ("memory_used", gpu.memory_used_bytes),
        ("memory_total", limit),
    ] {
        if value.is_none() {
            gpu.unsupported.push(field.to_string());
        }
    }
}

pub fn parse_macmon(text: &str) -> Result<Gpu, String> {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let value: Value =
        serde_json::from_str(line).map_err(|e| format!("macmon output is not JSON: {e}"))?;
    let soc = &value["soc"];
    let mut gpu = Gpu {
        utilization_percent: value["gpu_usage"][1]
            .as_f64()
            .map(|f| (f * 100.0).round() as u32),
        temperature_c: value["temp"]["gpu_temp_avg"]
            .as_f64()
            .filter(|t| *t > 0.0)
            .map(|t| t.round() as u32),
        power_watts: value["gpu_power"].as_f64(),
        ..Gpu::default()
    };
    match (soc["chip_name"].as_str(), soc["gpu_cores"].as_u64()) {
        (Some(chip), Some(cores)) => gpu.name = format!("{chip} ({cores}-core GPU)"),
        (Some(chip), None) => gpu.name = format!("{chip} GPU"),
        _ => gpu.unsupported.push("name".to_string()),
    }
    let missing = [
        ("utilization", gpu.utilization_percent.is_none()),
        ("temperature", gpu.temperature_c.is_none()),
        ("power", gpu.power_watts.is_none()),
        ("uuid", true),
    ];
    let names = missing
        .iter()
        .filter(|(_, gone)| *gone)
        .map(|(f, _)| f.to_string());
    gpu.unsupported.extend(names);
    Ok(gpu)
}

/// The GPU's memory in use and its clients from `ioreg`, GPU time
/// summed per process. A block that names no creator is skipped.
pub fn parse_ioreg(text: &str) -> Registry {
    let mut clients = Clients::new();
    let memory_used = text
        .split("\"Alloc system memory\"=")
        .nth(1)
        .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|digits| digits.parse::<u64>().ok());
    for block in text.split("+-o ").skip(1) {
        let creator = block.lines().find_map(|l| {
            l.split_once("\"IOUserClientCreator\" = \"pid ")
                .map(|(_, r)| r)
        });
        let Some((pid, name)) = creator.and_then(|c| c.trim_end_matches('"').split_once(", "))
        else {
            continue;
        };
        let Ok(pid) = pid.parse::<u32>() else {
            continue;
        };
        let time: u64 = block
            .split("\"accumulatedGPUTime\"=")
            .skip(1)
            .filter_map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .filter_map(|digits| digits.parse::<u64>().ok())
            .sum();
        let entry = clients.entry(pid).or_insert_with(|| (name.to_string(), 0));
        entry.1 = entry.1.saturating_add(time);
    }
    Registry {
        clients,
        memory_used,
    }
}

/// Processes whose GPU time grew between two readings `elapsed`
/// nanoseconds apart, busiest first, with their share of that
/// time. One seen in only one reading has no baseline: left out.
pub fn busy(before: &Clients, after: &Clients, elapsed: u64) -> Vec<GpuProcess> {
    if elapsed == 0 {
        return Vec::new();
    }
    let mut procs: Vec<GpuProcess> = after
        .iter()
        .filter_map(|(pid, (name, time))| {
            let (_, was) = before.get(pid)?;
            let grew = time.checked_sub(*was).filter(|d| *d > 0)?;
            Some(GpuProcess {
                pid: *pid,
                name: name.clone(),
                memory_bytes: None,
                model: None,
                busy_percent: Some(grew as f64 * 100.0 / elapsed as f64),
            })
        })
        .collect();
    procs.sort_by(|a, b| {
        b.busy_percent
            .partial_cmp(&a.busy_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    procs
}
