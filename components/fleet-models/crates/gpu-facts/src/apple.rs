//! Apple silicon GPU telemetry without root (GPU-2, decision
//! D-4): the GPU as a whole from `macmon pipe`, and the processes
//! using it from the GPU time `ioreg` keeps for each Metal client,
//! read before and after the macmon sample. The GPU shares the
//! machine's memory, so GPU memory is flagged unsupported.

use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::time::Instant;

use serde_json::Value;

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
/// The arguments that list the GPU's clients with their GPU time.
const IOREG_ARGS: [&str; 5] = ["-r", "-c", "AGXDeviceUserClient", "-d", "1"];

/// Per process: name, as the registry gives it (16 characters at
/// most), and nanoseconds of GPU time so far.
pub type Clients = BTreeMap<u32, (String, u64)>;

/// This Mac's GPU now. Blocking, about one second (macmon's
/// sample, with `--soc-info` for the chip name). A Mac without
/// macmon has no telemetry and says why. The registry cuts names
/// at 16 characters; `ps` has the whole program, and the arguments
/// that name a model.
pub fn collect() -> GpuFacts {
    let before = run(IOREG, &IOREG_ARGS).map(|text| parse_ioreg(&text));
    let start = Instant::now();
    let mut tried = Vec::new();
    let sample = MACMON.iter().find_map(|program| {
        run(program, &["pipe", "-s", "1", "--soc-info"])
            .map_err(|e| tried.push(e))
            .ok()
    });
    let elapsed = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let after = run(IOREG, &IOREG_ARGS).map(|text| parse_ioreg(&text));
    let Some(sample) = sample else {
        return GpuFacts {
            unavailable: Some(format!(
                "no macmon to read the Apple silicon GPU (brew install macmon): {}",
                tried.join("; ")
            )),
            ..GpuFacts::default()
        };
    };
    let source = Some("macmon".to_string());
    let mut facts = GpuFacts {
        source,
        ..GpuFacts::default()
    };
    match parse_macmon(&sample) {
        Ok(mut gpu) => {
            match (before, after) {
                (Ok(before), Ok(after)) => {
                    gpu.processes = busy(&before, &after, elapsed);
                    for process in &mut gpu.processes {
                        let pid = process.pid.to_string();
                        let ps = |f: &str| run(PS, &["-o", f, "-p", &pid]).unwrap_or_default();
                        let comm = ps("comm=");
                        let base = comm.trim().rsplit('/').next().filter(|b| !b.is_empty());
                        process.name = base.map_or(process.name.clone(), str::to_string);
                        process.model = GpuProcess::model_from_args(ps("args=").trim());
                    }
                }
                (Err(why), _) | (_, Err(why)) => {
                    gpu.unsupported.push("processes".to_string());
                    facts.problems.push(why);
                }
            }
            facts.gpus.push(gpu);
        }
        Err(why) => facts.problems.push(why),
    }
    facts
}

/// Run a program and return what it printed.
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let said = said.lines().next().unwrap_or("").trim().to_string();
        return Err(format!("{program} failed: {said}"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The GPU from one line of `macmon pipe`. A field macmon does
/// not give is listed in `unsupported`, never filled in.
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
        ("memory_used", true),
        ("memory_total", true),
        ("uuid", true),
    ];
    let names = missing
        .iter()
        .filter(|(_, gone)| *gone)
        .map(|(f, _)| f.to_string());
    gpu.unsupported.extend(names);
    Ok(gpu)
}

/// The GPU's clients from `ioreg`, GPU time summed per process.
/// A block that names no creator is skipped.
pub fn parse_ioreg(text: &str) -> Clients {
    let mut clients = Clients::new();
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
    clients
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
