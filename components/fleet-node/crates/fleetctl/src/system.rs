//! `fleetctl system`: this node as a machine. Host header, file
//! systems with space, and the latest stored wear reading per
//! drive. A source that fails is reported, never fatal.

use std::path::Path;

use catalog_types::config::{ConfigError, load};
use catalog_types::{NO_LABEL, NodeFacts, label_text};

use crate::cli::Format;
use crate::format::{align, human_bytes, render};

/// Run the command. Exit 0: every source answered; 1: some did
/// not (reasons on stderr for the human format, in the report
/// otherwise); 2: the configuration did not load.
pub fn run(config: &Path, format: Format, df: &Path) -> i32 {
    let facts = match facts(config, df) {
        Ok(facts) => facts,
        Err(err) => {
            eprintln!("fleetctl: {err}");
            return 2;
        }
    };
    print!("{}", render(&facts, format, human));
    if format == Format::Human {
        for problem in &facts.problems {
            eprintln!("fleetctl: {problem}");
        }
    }
    i32::from(!facts.problems.is_empty())
}

/// Load the configuration and collect the facts of this node.
pub fn facts(config: &Path, df: &Path) -> Result<NodeFacts, ConfigError> {
    Ok(node_facts::collect(&load(config)?, df))
}

/// The human form: a header line, then file systems and drives.
pub fn human(facts: &NodeFacts) -> String {
    let host = &facts.host;
    let or_unknown = |v: Option<String>| v.unwrap_or_else(|| "unknown".to_string());
    let mut out = format!(
        "{} ({}): {} {}, kernel {}, {} CPUs, {} RAM, up {}\n",
        facts.node,
        facts.role.as_deref().unwrap_or("role unknown"),
        host.os,
        host.arch,
        or_unknown(host.kernel.clone()),
        or_unknown(host.cpus.map(|n| n.to_string())),
        or_unknown(host.memory_bytes.map(human_bytes)),
        or_unknown(
            host.uptime_seconds
                .map(|s| format!("{}d {}h", s / 86400, s % 86400 / 3600))
        ),
    );
    out.push_str("\nFILE SYSTEMS\n");
    out.push_str(&align(&filesystem_rows(facts), &[4, 5, 6, 7]));
    out.push_str("\nDRIVE WEAR\n");
    match facts.drives.is_empty() {
        true => out.push_str("no stored wear snapshots for this node\n"),
        false => out.push_str(&align(&drive_rows(facts), &[4, 5, 6, 7])),
    }
    out
}

/// Heading and one row per file system.
fn filesystem_rows(facts: &NodeFacts) -> Vec<Vec<String>> {
    let headings = [
        "MOUNT", "LABEL", "DEVICE", "TYPE", "SIZE", "USED", "FREE", "USE%",
    ];
    let mut rows = vec![headings.map(str::to_string).to_vec()];
    rows.extend(facts.filesystems.iter().map(|f| {
        vec![
            f.mount_point.clone(),
            f.label.clone().unwrap_or_else(|| NO_LABEL.to_string()),
            f.device.clone(),
            f.fs_type.clone().unwrap_or_else(|| "unknown".to_string()),
            human_bytes(f.size_bytes),
            human_bytes(f.used_bytes),
            human_bytes(f.free_bytes),
            // As df does: of the space ordinary users can use.
            format!(
                "{}%",
                f.used_bytes * 100 / (f.used_bytes + f.free_bytes).max(1)
            ),
        ]
    }));
    rows
}

/// Heading and one row per drive; a field the drive does not
/// report prints as `n/a`.
fn drive_rows(facts: &NodeFacts) -> Vec<Vec<String>> {
    let headings = [
        "DEVICE",
        "LABEL",
        "MODEL",
        "SERIAL",
        "WEAR",
        "SPARE",
        "TB WRITTEN",
        "TEMP",
        "HEALTH",
        "AS OF",
    ];
    let na = || "n/a".to_string();
    let mut rows = vec![headings.map(str::to_string).to_vec()];
    rows.extend(facts.drives.iter().map(|d| {
        let spare = d.spare_pct.map(|s| match d.spare_threshold_pct {
            Some(t) => format!("{s}% (min {t}%)"),
            None => format!("{s}%"),
        });
        vec![
            d.device.clone(),
            label_text(&d.labels),
            d.model.clone().unwrap_or_else(na),
            d.serial.clone().unwrap_or_else(na),
            d.wear_pct.map_or_else(na, |w| format!("{w}%")),
            spare.unwrap_or_else(na),
            d.written_tb.map_or_else(na, |t| format!("{t:.2}")),
            d.temperature_c.map_or_else(na, |t| format!("{t} C")),
            d.health.clone().unwrap_or_else(na),
            d.collected_at.clone(),
        ]
    }));
    rows
}
