//! Everything this node reports about itself as a machine. A
//! source that fails becomes a line in `problems`; the rest of
//! the report is still produced.

use std::path::Path;

use catalog_types::{NodeConfig, NodeFacts};

/// Collect the facts of this node. `df` is the `df` binary.
pub fn collect(config: &NodeConfig, df: &Path) -> NodeFacts {
    let mut problems = Vec::new();
    let filesystems = crate::filesystems::collect(df)
        .map_err(|e| problems.push(e))
        .unwrap_or_default();
    let drives = match &config.wear {
        Some(wear) => {
            let (drives, mut why) = crate::drives::drive_wear(
                &wear.snapshots,
                &config.node.name,
                wear.rate_window_days.unwrap_or(30.0),
            );
            problems.append(&mut why);
            drives
        }
        None => Vec::new(),
    };
    NodeFacts {
        node: config.node.name.clone(),
        role: config.node.role.clone(),
        generated_at: None,
        problems,
        host: crate::host::host_facts(),
        filesystems,
        drives,
    }
}
