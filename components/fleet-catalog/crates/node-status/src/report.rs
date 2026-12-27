//! The status of a node: every indicator, worst first, with the
//! counts per level; its text form; and the exit code of
//! `fleetctl status`.

use catalog_types::{Indicator, Level, NodeFacts, NodeStatus};

use crate::judge::{gray, word};
use crate::rules::Rules;

/// Judge the facts of a node at the time `now` (RFC 3339).
pub fn status(facts: &NodeFacts, rules: &Rules, now: &str) -> NodeStatus {
    let node = facts.node.as_str();
    let mut indicators: Vec<Indicator> = Vec::new();
    for drive in &facts.drives {
        let limits = rules.drive(node, drive.serial.as_deref(), &drive.device);
        indicators.extend(crate::drives::indicators(drive, &limits, now));
    }
    if facts.drives.is_empty() {
        let why =
            "no wear readings stored for this node: run wearctl snapshot, and set [wear] snapshots";
        indicators.push(gray("snapshot-age", "Wear reading age", "drives", why));
    }
    for fs in &facts.filesystems {
        let root = crate::space::is_root(&fs.mount_point);
        let limits = rules.space(node, &fs.mount_point, root);
        indicators.extend(crate::space::indicator(fs, &limits));
    }
    if facts.filesystems.is_empty() {
        indicators.push(gray(
            "free-space",
            "Free space",
            "file systems",
            "no file systems reported",
        ));
    }
    // Worst first; among equals, the order they were measured in.
    // Gray sorts after green: unknown is listed last, though it
    // is never counted as good.
    let rank = |level: Level| match level {
        Level::Red => 0,
        Level::Yellow => 1,
        Level::Green => 2,
        Level::Gray => 3,
    };
    indicators.sort_by_key(|i| rank(i.level));
    let count = |level: Level| indicators.iter().filter(|i| i.level == level).count() as u32;
    NodeStatus {
        node: node.to_string(),
        generated_at: now.to_string(),
        worst: indicators
            .iter()
            .map(|i| i.level)
            .max()
            .unwrap_or(Level::Gray),
        red: count(Level::Red),
        yellow: count(Level::Yellow),
        green: count(Level::Green),
        gray: count(Level::Gray),
        indicators,
    }
}

/// The text form: a summary line, then one line per indicator
/// with its level as a word.
pub fn table(status: &NodeStatus) -> String {
    let mut out = format!(
        "{}: {} ({} action needed, {} attention, {} ok, {} unknown)\n",
        status.node,
        word(status.worst),
        status.red,
        status.yellow,
        status.green,
        status.gray
    );
    let wide = |of: fn(&Indicator) -> usize| status.indicators.iter().map(of).max().unwrap_or(0);
    let (labels, subjects) = (wide(|i| i.label.len()), wide(|i| i.subject.len()));
    for i in &status.indicators {
        let line = format!(
            "{:<9}  {:<labels$}  {:<subjects$}  {}",
            word(i.level),
            i.label,
            i.subject,
            i.text
        );
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Exit code of `fleetctl status`: 0 nothing yellow or red, 1
/// something yellow, 2 something red.
pub fn exit_code(status: &NodeStatus) -> i32 {
    match (status.red, status.yellow) {
        (0, 0) => 0,
        (0, _) => 1,
        _ => 2,
    }
}

/// Print the status in `format` (`human`, `toml`, `json`) and
/// give the exit code.
pub fn run(status: &NodeStatus, format: &str) -> i32 {
    let text = match format {
        "json" => serde_json::to_string_pretty(status)
            .map(|s| s + "\n")
            .map_err(|e| e.to_string()),
        "toml" => toml::to_string(status).map_err(|e| e.to_string()),
        _ => Ok(table(status)),
    };
    match text {
        Ok(text) => print!("{text}"),
        Err(why) => eprintln!("fleetctl: cannot write the status: {why}"),
    }
    exit_code(status)
}
