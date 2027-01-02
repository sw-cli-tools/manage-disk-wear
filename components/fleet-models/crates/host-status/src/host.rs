//! Memory available, swap in use, and load per CPU.

use catalog_types::{HostFacts, Indicator, Level};
use node_status::judge::{gray, judge, limits_text, measured};
use node_status::rules::{Limits, Rules};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// The limits of one table of the thresholds file: the node's
/// own, else the built-in one.
pub fn limits(rules: &Rules, of: fn(&node_status::rules::RulesFile) -> Option<Limits>) -> Limits {
    let unset = Limits {
        yellow: f64::NAN,
        red: f64::NAN,
    };
    of(&rules.own).or(of(&rules.builtin)).unwrap_or(unset)
}

/// The indicators of the host itself. What it does not report is
/// gray with the reason; a host without swap has no swap line.
pub fn indicators(host: &HostFacts, rules: &Rules) -> Vec<Indicator> {
    let subject = "host";
    let mut found = Vec::new();
    let (id, label) = ("memory", "Memory available");
    found.push(match host.memory_available_bytes.zip(host.memory_bytes) {
        Some((available, total)) if total > 0 => {
            let limits = limits(rules, |t| t.memory);
            let pct = available as f64 * 100.0 / total as f64;
            let (free, all) = (available as f64 / GIB, total as f64 / GIB);
            let text = format!("{pct:.0}% available ({free:.1} of {all:.1} GiB)");
            let mut made = measured(id, label, subject, judge(pct, limits), pct, text);
            made.limits = Some(limits_text(limits, "%"));
            made
        }
        _ if host.os == "macos" => gray(
            id,
            label,
            subject,
            "available memory is not read on macOS yet",
        ),
        _ => gray(
            id,
            label,
            subject,
            "this host does not report its available memory",
        ),
    });
    if let Some((total, used)) = host
        .swap_total_bytes
        .zip(host.swap_used_bytes)
        .filter(|s| s.0 > 0)
    {
        let limits = limits(rules, |t| t.swap);
        let pct = used as f64 * 100.0 / total as f64;
        let text = format!(
            "{pct:.0}% in use ({:.1} of {:.1} GiB)",
            used as f64 / GIB,
            total as f64 / GIB
        );
        // Any swap in use writes to the drive: none is green, some
        // is yellow (from the yellow limit, 0 by default), and above
        // the red limit (half by default) it is red; exactly at the
        // red limit is still "up to half".
        let level = if pct.is_nan() {
            Level::Gray
        } else if used == 0 {
            Level::Green
        } else if pct > limits.red {
            Level::Red
        } else if pct >= limits.yellow {
            Level::Yellow
        } else {
            Level::Green
        };
        let mut made = measured("swap", "Swap in use", subject, level, pct, text);
        made.limits = Some(format!(
            "green when none is used, yellow up to {:.0}%, red above {:.0}%",
            limits.red, limits.red
        ));
        found.push(made);
    }
    let (id, label) = ("load", "Load per CPU");
    found.push(match host.load.zip(host.cpus.filter(|n| *n > 0)) {
        Some(([one, _, fifteen], cpus)) => {
            let limits = limits(rules, |t| t.load);
            let per = |load: f64| load / f64::from(cpus);
            // A burst is yellow at most; red needs the load to
            // have stayed for 15 minutes.
            let level = match (per(fifteen) >= limits.red, per(one) >= limits.yellow) {
                (true, _) => Level::Red,
                (false, true) => Level::Yellow,
                (false, false) => Level::Green,
            };
            let text = format!(
                "{:.2} per CPU (load {one:.2} on {cpus} CPUs; {:.2} per CPU over 15 minutes)",
                per(one),
                per(fifteen)
            );
            let mut made = measured(id, label, subject, level, per(one), text);
            made.limits = Some(format!(
                "yellow at {} or more over 1 minute, red at {} or more over 15 minutes",
                limits.yellow, limits.red
            ));
            made
        }
        None => gray(
            id,
            label,
            subject,
            "this host does not report its load or its CPUs",
        ),
    });
    found
}
