//! Memory free and temperature of each GPU.

use catalog_types::Indicator;
use gpu_facts::GpuFacts;
use node_status::judge::{gray, judge, limits_text, measured};
use node_status::rules::Rules;

use crate::host::limits;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Two indicators per GPU. A node without a GPU source has none:
/// that is not something to measure. A value the GPU does not
/// report is gray.
pub fn indicators(facts: &GpuFacts, rules: &Rules) -> Vec<Indicator> {
    let mut found = Vec::new();
    for gpu in &facts.gpus {
        let subject = format!("GPU {} ({})", gpu.index, gpu.name);
        let (id, label) = ("gpu-memory", "GPU memory free");
        found.push(match gpu.memory_used_bytes.zip(gpu.memory_total_bytes) {
            Some((used, total)) if total > 0 => {
                let limits = limits(rules, |t| t.gpu_memory);
                let pct = total.saturating_sub(used) as f64 * 100.0 / total as f64;
                let text = format!(
                    "{pct:.0}% free ({:.1} of {:.1} GiB in use)",
                    used as f64 / GIB,
                    total as f64 / GIB
                );
                let mut made = measured(id, label, &subject, judge(pct, limits), pct, text);
                made.limits = Some(limits_text(limits, "%"));
                made
            }
            _ => gray(id, label, &subject, "this GPU does not report its memory"),
        });
        let (id, label) = ("gpu-temperature", "GPU temperature");
        found.push(match gpu.temperature_c {
            Some(celsius) => {
                let limits = limits(rules, |t| t.gpu_temperature);
                let value = f64::from(celsius);
                let level = judge(value, limits);
                let mut made = measured(id, label, &subject, level, value, format!("{celsius} C"));
                made.limits = Some(limits_text(limits, " C"));
                made
            }
            None => gray(
                id,
                label,
                &subject,
                "this GPU does not report its temperature",
            ),
        });
    }
    found
}
