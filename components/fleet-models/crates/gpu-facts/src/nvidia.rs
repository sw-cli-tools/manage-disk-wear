//! `nvidia-smi` in query mode: CSV without header or units, one
//! call for the GPUs and one for the compute processes.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::types::{Gpu, GpuFacts, GpuProcess};

/// The GPU fields asked for, in order.
pub const GPU_QUERY: &str =
    "index,name,uuid,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw";
/// The process fields asked for, in order.
pub const APP_QUERY: &str = "gpu_uuid,pid,process_name,used_memory";

/// The output form asked of `nvidia-smi`.
const FORMAT: &str = "--format=csv,noheader,nounits";
/// Bytes in the mebibytes `nvidia-smi` counts memory in.
const MIB: u64 = 1024 * 1024;

/// This node's GPUs now. Blocking. A node without `nvidia-smi`
/// has no telemetry and says why; that is not an error.
pub fn collect(nvidia_smi: &Path) -> GpuFacts {
    let gpus = match run(nvidia_smi, &[&format!("--query-gpu={GPU_QUERY}"), FORMAT]) {
        Ok(text) => text,
        Err(why) => {
            if cfg!(target_os = "macos") {
                return crate::apple::collect();
            }
            return GpuFacts {
                unavailable: Some(why),
                ..GpuFacts::default()
            };
        }
    };
    // Without the process list the GPUs are still worth showing.
    let apps = run(
        nvidia_smi,
        &[&format!("--query-compute-apps={APP_QUERY}"), FORMAT],
    );
    let mut facts = parse(&gpus, apps.as_deref().unwrap_or(""));
    facts.problems.extend(apps.err());
    facts
}

/// Run a program (here `nvidia-smi`; also the Mac tools of
/// `apple`) and return what it printed, or why it could not.
pub fn run(program: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", program.display()))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let said = said.lines().next().unwrap_or("").trim().to_string();
        return Err(format!("{} failed: {said}", program.display()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Facts from the output of the two queries. A line that does
/// not fit is a problem; a value the driver marks as not
/// available is listed in the GPU's `unsupported`.
pub fn parse(gpus: &str, apps: &str) -> GpuFacts {
    let mut facts = GpuFacts {
        source: Some("nvidia-smi".to_string()),
        ..GpuFacts::default()
    };
    for line in gpus.lines().filter(|l| !l.trim().is_empty()) {
        match gpu(line) {
            Some(gpu) => facts.gpus.push(gpu),
            None => facts.problems.push(format!("unreadable GPU line: {line}")),
        }
    }
    for line in apps.lines().filter(|l| !l.trim().is_empty()) {
        // The process name is the one field that may hold a comma.
        let (head, memory) = line.rsplit_once(',').unwrap_or((line, ""));
        let mut fields = head.splitn(3, ',').map(str::trim);
        let (uuid, pid, name) = (fields.next(), fields.next(), fields.next());
        let owner = facts
            .gpus
            .iter_mut()
            .find(|g| Some(g.uuid.as_str()) == uuid);
        match (owner, pid.and_then(|p| p.parse().ok()), name) {
            (Some(gpu), Some(pid), Some(name)) => gpu.processes.push(GpuProcess {
                pid,
                name: name.to_string(),
                memory_bytes: memory.trim().parse::<u64>().ok().map(|mib| mib * MIB),
                model: None,
                busy_percent: None,
            }),
            _ => facts
                .problems
                .push(format!("unreadable process line: {line}")),
        }
    }
    for gpu in &mut facts.gpus {
        crate::model_lookup::enrich(&mut gpu.processes);
    }
    facts
}

/// One GPU from one CSV line in `GPU_QUERY` order.
fn gpu(line: &str) -> Option<Gpu> {
    // The name is the one field that may hold a comma.
    let (index, rest) = line.split_once(',')?;
    let tail: Vec<&str> = rest.rsplitn(7, ',').map(str::trim).collect();
    let [power, temperature, total, used, utilization, uuid, name] = tail[..] else {
        return None;
    };
    let mut gpu = Gpu {
        index: index.trim().parse().ok()?,
        name: name.to_string(),
        uuid: uuid.to_string(),
        ..Gpu::default()
    };
    let mut read = |field: &str, text: &str| {
        let value = text
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0);
        if value.is_none() {
            gpu.unsupported.push(field.to_string());
        }
        value
    };
    let utilization = read("utilization_percent", utilization);
    let used = read("memory_used_bytes", used);
    let total = read("memory_total_bytes", total);
    let temperature = read("temperature_c", temperature);
    gpu.power_watts = read("power_watts", power);
    gpu.utilization_percent = utilization.map(|v| v as u32);
    gpu.memory_used_bytes = used.map(|v| v as u64 * MIB);
    gpu.memory_total_bytes = total.map(|v| v as u64 * MIB);
    gpu.temperature_c = temperature.map(|v| v as u32);
    (!gpu.uuid.is_empty()).then_some(gpu)
}
