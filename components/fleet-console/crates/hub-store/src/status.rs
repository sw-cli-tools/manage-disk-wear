//! The status of the whole fleet (`docs/features.md` STA-6,
//! STA-11): each node's own indicators as last pulled, plus the
//! one thing only a hub can judge, whether the node answers.

use catalog_types::{FleetStatus, FleetView, Indicator, Level, NodeStatusView, NodeView};
use chrono::DateTime;
use node_status::Rules;
use node_status::judge::{gray, judge, limits_text, measured};
use self_update::version::{Relation, commit_of, relate};

/// What the hub judges node builds against: its own build, and the
/// checkout (with `git`) whose history says which is newer.
#[derive(Debug, Clone)]
pub struct HubBuild {
    /// The hub's build name (`0.1.0-85a0369`).
    pub build: String,
    /// The compatibility number of the hub's code.
    pub compat: u32,
    /// The `git` program.
    pub git: std::path::PathBuf,
    /// The hub's checkout of this repository.
    pub repo: std::path::PathBuf,
}

/// Whether the hub reaches `node`, judged at `now` (RFC 3339) by
/// how long it has been silent. A node whose absence is expected
/// is gray while offline; one never seen is yellow: the hub
/// cannot say for how long.
pub fn reach(node: &NodeView, rules: &Rules, now: &str) -> Indicator {
    let (limits, expected) = rules.reach(&node.name);
    let (id, label) = ("reachability", "Reachable");
    let parse = |stamp: &str| DateTime::parse_from_rfc3339(stamp).ok();
    let silent = node.last_seen.as_deref().and_then(parse).zip(parse(now));
    let minutes = silent.map(|(seen, now)| ((now - seen).num_seconds() as f64 / 60.0).max(0.0));
    let ago = minutes.map(|m| match m {
        m if m < 1.5 => "a minute".to_string(),
        m if m < 90.0 => format!("{m:.0} minutes"),
        m if m < 36.0 * 60.0 => format!("{:.0} hours", m / 60.0),
        m => format!("{:.0} days", m / 1440.0),
    });
    let mut made = match (node.online, expected, minutes, ago) {
        (true, ..) => measured(
            id,
            label,
            &node.name,
            Level::Green,
            0.0,
            "online".to_string(),
        ),
        (false, true, _, ago) => {
            let seen = ago.map_or("never seen".to_string(), |a| format!("last seen {a} ago"));
            gray(
                id,
                label,
                &node.name,
                &format!("offline, as expected for this node; {seen}"),
            )
        }
        (false, false, Some(minutes), Some(ago)) => {
            let text = format!("offline, last seen {ago} ago");
            measured(
                id,
                label,
                &node.name,
                judge(minutes, limits).max(Level::Yellow),
                minutes,
                text,
            )
        }
        (false, false, ..) => {
            let text = "offline, not seen by this hub yet".to_string();
            measured(id, label, &node.name, Level::Yellow, 0.0, text)
        }
    };
    made.limits = Some(limits_text(limits, " minutes offline"));
    made.measured_at = node.last_seen.clone();
    made.advice = node_status::report::advice(id, made.level).map(str::to_string);
    made
}

/// Whether `node` is compatible with the hub, judged by the
/// compatibility numbers alone: red when the node's is lower (or
/// missing: the node must update) or higher (the hub must). Equal
/// numbers are green whatever the commits; the text still names
/// both commits and which is newer, as information.
pub fn build(node: &NodeView, hub: &HubBuild) -> Indicator {
    let (id, label) = ("build", "Build");
    let host = node.facts.as_ref().map(|f| &f.host);
    let theirs = host
        .and_then(|h| h.build.clone())
        .unwrap_or_else(|| "an unstaged build".to_string());
    let number = host.and_then(|h| h.compat);
    let ours = &hub.build;
    let relation = match (commit_of(&theirs), commit_of(ours)) {
        (Some(a), Some(b)) => relate(&hub.git, &hub.repo, a, b),
        _ => Relation::Unknown,
    };
    let commits = match relation {
        Relation::Same => "the same commit as the hub".to_string(),
        Relation::Older => format!("older than the hub's {ours}"),
        Relation::Newer => format!("newer than the hub's {ours}"),
        Relation::Diverged => format!("a different branch from the hub's {ours}"),
        Relation::Unknown => format!("the hub runs {ours}"),
    };
    let update_node = "Update this node: press Update in Systems, or run fleetctl update on it.";
    let update_hub =
        "Update the hub's machine, so it serves the newer console and understands this node.";
    let (level, text, advice) = match number {
        Some(n) if n == hub.compat => (
            Level::Green,
            format!("{theirs}, compatible ({n}); {commits}"),
            None,
        ),
        Some(n) if n > hub.compat => (
            Level::Red,
            format!(
                "hub update needed: compatibility {n}, the hub's is {}; runs {theirs}, {commits}",
                hub.compat
            ),
            Some(update_hub),
        ),
        n => {
            let n = n.map_or("not reported".to_string(), |n| n.to_string());
            (
                Level::Red,
                format!(
                    "node update needed: compatibility {n}, the hub's is {}; runs {theirs}, {commits}",
                    hub.compat
                ),
                Some(update_node),
            )
        }
    };
    let mut made = measured(id, label, &node.name, level, 0.0, text);
    made.advice = advice.map(str::to_string);
    made
}

/// The fleet's status at `now`: nodes worst first, and the counts
/// of what is current. An offline node keeps its last indicators
/// for showing, but only its reachability counts.
pub fn fleet_status(
    view: &FleetView,
    rules: &Rules,
    now: &str,
    hub: Option<&HubBuild>,
) -> FleetStatus {
    let mut counts = [0u32; 4];
    let slot = |level: Level| match level {
        Level::Red => 0,
        Level::Yellow => 1,
        Level::Green => 2,
        Level::Gray => 3,
    };
    let mut nodes: Vec<NodeStatusView> = Vec::new();
    for node in &view.nodes {
        let reach = reach(node, rules, now);
        counts[slot(reach.level)] += 1;
        let current = node.status.as_ref().filter(|_| node.online);
        for indicator in current.iter().flat_map(|s| &s.indicators) {
            counts[slot(indicator.level)] += 1;
        }
        let build = hub.map(|h| build(node, h));
        let mut worst = current.map_or(reach.level, |s| s.worst.max(reach.level));
        if let Some(b) = build.as_ref().filter(|_| node.online) {
            counts[slot(b.level)] += 1;
            worst = worst.max(b.level);
        }
        nodes.push(NodeStatusView {
            name: node.name.clone(),
            online: node.online,
            last_seen: node.last_seen.clone(),
            worst,
            reach,
            build,
            status: node.status.clone(),
        });
    }
    nodes.sort_by_key(|n| slot(n.worst));
    FleetStatus {
        hub: view.hub.clone(),
        generated_at: now.to_string(),
        red: counts[0],
        yellow: counts[1],
        green: counts[2],
        gray: counts[3],
        nodes,
    }
}
