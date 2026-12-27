//! The status of the whole fleet (`docs/features.md` STA-6,
//! STA-11): each node's own indicators as last pulled, plus the
//! one thing only a hub can judge, whether the node answers.

use catalog_types::{FleetStatus, FleetView, Indicator, Level, NodeStatusView, NodeView};
use chrono::DateTime;
use node_status::Rules;
use node_status::judge::{gray, judge, limits_text, measured};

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

/// The fleet's status at `now`: nodes worst first, and the counts
/// of what is current. An offline node keeps its last indicators
/// for showing, but only its reachability counts.
pub fn fleet_status(view: &FleetView, rules: &Rules, now: &str) -> FleetStatus {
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
        let worst = current.map_or(reach.level, |s| s.worst.max(reach.level));
        nodes.push(NodeStatusView {
            name: node.name.clone(),
            online: node.online,
            last_seen: node.last_seen.clone(),
            worst,
            reach,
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
