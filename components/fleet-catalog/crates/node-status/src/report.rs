//! The status of a node: every indicator, worst first, with the
//! counts per level; its text form; and the exit code of
//! `fleetctl status`.

use std::collections::BTreeMap;

use catalog_types::{Indicator, Level, NodeFacts, NodeReport, NodeStatus};

use crate::judge::{gray, word};
use crate::rules::Rules;

/// Judge the facts of a node at the time `now` (RFC 3339). With
/// the node's project `report`, the build output of its checkouts
/// is judged per file system too.
pub fn status(
    facts: &NodeFacts,
    report: Option<&NodeReport>,
    rules: &Rules,
    now: &str,
) -> NodeStatus {
    let node = facts.node.as_str();
    let mut indicators: Vec<Indicator> = Vec::new();
    for drive in &facts.drives {
        let limits = rules.drive(
            node,
            drive.serial.as_deref(),
            &drive.device,
            drive.kind.as_deref(),
        );
        indicators.extend(crate::drives::indicators(drive, &limits, now));
    }
    if facts.drives.is_empty() {
        let why =
            "no wear readings stored for this node: run wearctl snapshot, and set [wear] snapshots";
        indicators.push(gray("snapshot-age", "Wear reading age", "drives", why));
    }
    let mut build: BTreeMap<&str, u64> = BTreeMap::new();
    for placement in report.iter().flat_map(|r| &r.placements) {
        let mount = crate::space::mount_of(&placement.path, &facts.filesystems);
        if let (Some(mount), Some(usage)) = (mount, &placement.usage) {
            *build.entry(mount).or_default() += usage.build_bytes;
        }
    }
    // APFS volumes of one container are one space (same size, same
    // free): one line for it, on the data volume when there is
    // one, else on the first.
    let apfs = |fs: &catalog_types::FileSystem| fs.fs_type.as_deref() == Some("apfs");
    let same = |a: &catalog_types::FileSystem, b: &catalog_types::FileSystem| {
        apfs(a) && apfs(b) && (a.size_bytes, a.free_bytes) == (b.size_bytes, b.free_bytes)
    };
    let data = "/System/Volumes/Data";
    let stands_for = |i: usize| {
        let fs = &facts.filesystems[i];
        let twins = || {
            facts
                .filesystems
                .iter()
                .enumerate()
                .filter(|(_, o)| same(fs, o))
        };
        let chosen = twins()
            .find(|(_, o)| o.mount_point == data)
            .or_else(|| twins().next());
        chosen.is_none_or(|(at, _)| at == i)
    };
    for (i, fs) in facts.filesystems.iter().enumerate() {
        if !stands_for(i) {
            continue;
        }
        let root = crate::space::is_root(&fs.mount_point);
        let limits = rules.space(node, &fs.mount_point, root);
        let named = |mut made: Indicator| {
            let label = fs.label.as_deref().unwrap_or(catalog_types::NO_LABEL);
            made.name = Some(label.to_string());
            made
        };
        indicators.extend(crate::space::indicator(fs, &limits).map(named));
        let built = build.get(fs.mount_point.as_str());
        let built = built.and_then(|b| crate::space::build_output(fs, *b, &limits));
        indicators.extend(built.map(named));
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
    for indicator in &mut indicators {
        indicator.advice = advice(&indicator.id, indicator.level).map(str::to_string);
    }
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

/// What to do about an indicator that is yellow or red (STA-9).
pub fn advice(id: &str, level: Level) -> Option<&'static str> {
    if !matches!(level, Level::Yellow | Level::Red) {
        return None;
    }
    Some(match (id, level) {
        ("free-space", _) => {
            "Delete build output of checkouts on this file system (Projects, sorted by build output), or move data off it."
        }
        ("build-output", _) => {
            "Clean the build output of the largest checkouts here; keep the binaries if they are in use."
        }
        ("wear-rate" | "time-left", _) => {
            "Move write-heavy work (builds, agent logs, caches) from this drive to a replaceable one."
        }
        ("wear-used", Level::Red) => {
            "Plan this drive's replacement, and move work that writes a lot off it."
        }
        ("wear-used", _) => "Watch the wear rate of this drive; keep write-heavy work off it.",
        ("spare" | "drive-health", _) => "Back up what is on this drive and plan its replacement.",
        ("drive-age" | "power-on-hours", Level::Red) => {
            "This drive is past its estimated service life: replace it, and do not keep the only copy of anything on it."
        }
        ("drive-age" | "power-on-hours", _) => {
            "This drive is nearing the end of its estimated service life: plan its replacement."
        }
        ("bad-sectors", _) => {
            "Back up what is on this drive; growing sector counts mean it is failing."
        }
        ("unexpected", _) => {
            "Check this reading by hand (smartctl -x on the node); it may be a swapped drive, a bridge that misreports, or a fault."
        }
        ("drive-temperature", _) => {
            "Check this drive's airflow and what is writing to it; heat shortens its life."
        }
        ("memory", _) => {
            "Find what is using the memory (the node's terminal: top); a model server or a build may need moving to another node."
        }
        ("swap", _) => {
            "This node is swapping, which writes to its drive: stop or move what does not fit in memory."
        }
        ("load", _) => {
            "More is running than this node has CPUs for: move a build or an agent to another node."
        }
        ("gpu-memory", _) => {
            "Stop a model server on this GPU, or run a smaller model, before starting another."
        }
        ("gpu-temperature", _) => "Check this GPU's cooling and load.",
        ("model-server", _) => {
            "Open the server's console in the Models view to see why, then restart it."
        }
        ("certificate", Level::Red) => {
            "Issue a new certificate for this node now (fleetctl tls cert) and restart its node manager: browsers and hubs refuse an expired one."
        }
        ("certificate", _) => {
            "Issue a new certificate for this node (fleetctl tls cert) and restart its node manager."
        }
        ("snapshot-age", _) => "Run wearctl snapshot on this node and check that it runs daily.",
        ("reachability", _) => {
            "Check that the machine is on and that its node manager (fleetctl serve) runs."
        }
        _ => return None,
    })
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
    // The drive's or file system's own name, where it has one to
    // show; blank for lines that are not about storage.
    let names = wide(|i| i.name.as_ref().map_or(0, String::len));
    for i in &status.indicators {
        let line = format!(
            "{:<9}  {:<labels$}  {:<subjects$}  {:<names$}  {}",
            word(i.level),
            i.label,
            i.subject,
            i.name.as_deref().unwrap_or(""),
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
