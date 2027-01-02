//! `fleetctl gpu`: this node's GPUs on the command line.

use std::path::Path;

use crate::types::GpuFacts;

/// Print this node's GPU telemetry as `format` (`human`, `toml`
/// or `json`). Exit 0: printed; 1: printed, but this node has no
/// telemetry or some of it was unreadable; 2: could not print.
pub fn run(nvidia_smi: &Path, format: &str) -> i32 {
    let facts = crate::collect(nvidia_smi);
    let text = match format {
        "json" => serde_json::to_string_pretty(&facts).map_err(|e| e.to_string()),
        "toml" => toml::to_string(&facts).map_err(|e| e.to_string()),
        _ => Ok(table(&facts)),
    };
    match text {
        Ok(text) => println!("{}", text.trim_end()),
        Err(why) => {
            eprintln!("fleetctl: cannot print the GPU facts: {why}");
            return 2;
        }
    }
    i32::from(facts.unavailable.is_some() || !facts.problems.is_empty())
}

/// Gibibytes with one decimal, or "n/a".
fn gib(bytes: Option<u64>) -> String {
    bytes.map_or_else(
        || "n/a".to_string(),
        |b| format!("{:.1} GiB", b as f64 / 1_073_741_824.0),
    )
}

/// The human form: one block per GPU, its processes indented.
pub fn table(facts: &GpuFacts) -> String {
    if let Some(why) = &facts.unavailable {
        return format!("no GPU telemetry on this node: {why}");
    }
    if facts.gpus.is_empty() {
        return "no GPUs reported".to_string();
    }
    let or_na = |value: Option<String>| value.unwrap_or_else(|| "n/a".to_string());
    let mut lines = Vec::new();
    for gpu in &facts.gpus {
        lines.push(format!(
            "GPU {} {}: {} busy, memory {} of {}, {}, {}",
            gpu.index,
            gpu.name,
            or_na(gpu.utilization_percent.map(|v| format!("{v}%"))),
            gib(gpu.memory_used_bytes),
            gib(gpu.memory_total_bytes),
            or_na(gpu.temperature_c.map(|v| format!("{v} C"))),
            or_na(gpu.power_watts.map(|v| format!("{v:.0} W"))),
        ));
        for process in &gpu.processes {
            let model = process
                .model
                .as_deref()
                .map(|m| format!(" -- {m}"))
                .unwrap_or_default();
            let held = match (process.memory_bytes, process.busy_percent) {
                (None, Some(pct)) => format!("{pct:.1}% busy"),
                (bytes, _) => gib(bytes),
            };
            lines.push(format!(
                "  pid {:<8} {:>10}  {}{}",
                process.pid, held, process.name, model
            ));
        }
    }
    lines.extend(facts.problems.iter().map(|p| format!("problem: {p}")));
    lines.join("\n")
}
