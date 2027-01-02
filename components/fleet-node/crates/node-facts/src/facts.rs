//! Everything this node reports about itself as a machine. A
//! source that fails becomes a line in `problems`; the rest of
//! the report is still produced.

use std::path::Path;

use catalog_types::{NodeConfig, NodeFacts};

/// Collect the facts of this node. `df` is the `df` binary.
pub fn collect(config: &NodeConfig, df: &Path) -> NodeFacts {
    let mut problems = Vec::new();
    let mut filesystems = crate::filesystems::collect(df)
        .map_err(|e| problems.push(e))
        .unwrap_or_default();
    let history = config.status.as_ref().and_then(|s| s.space_history.clone());
    let history = history.unwrap_or_else(|| "state/space-history.toml".into());
    if let Err(why) = crate::history::attach(&history, &mut filesystems) {
        problems.push(why);
    }
    // The names the owner gave them: read, never made up.
    let labels = drive_labels::read(drive_labels::Source::default());
    // What names a drive: (a device that holds a file system, its
    // label). macOS mounts its own volumes (VM, Preboot, Update,
    // Data) under /System/Volumes/; they are the system's names,
    // not the owner's, and are left out of the drive's.
    let mut mounted: Vec<(String, String)> = Vec::new();
    for fs in &mut filesystems {
        let volume = labels.volume(&fs.device, &fs.mount_point);
        fs.label = volume.label;
        if let Some(label) = &fs.label
            && !fs.mount_point.starts_with("/System/Volumes/")
        {
            mounted.extend(volume.on.into_iter().map(|on| (on, label.clone())));
        }
    }
    let mut drives = match &config.wear {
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
    for drive in &mut drives {
        drive.labels = labels.drive(&drive.device, &mounted);
    }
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

/// The 1, 5 and 15 minute load averages from Linux
/// `/proc/loadavg` text (`0.52 0.41 0.30 1/823 4242`) or macOS
/// `sysctl -n vm.loadavg` text (`{ 1.82 1.71 1.65 }`).
pub fn parse_load(text: &str) -> Option<[f64; 3]> {
    let mut numbers = text
        .split_whitespace()
        .filter(|word| *word != "{")
        .map(str::parse::<f64>);
    let mut next = || numbers.next()?.ok().filter(|n| n.is_finite() && *n >= 0.0);
    Some([next()?, next()?, next()?])
}

/// Swap total and used, in bytes, from macOS `sysctl -n
/// vm.swapusage` text (`total = 2048.00M  used = 1024.50M  free
/// = 1023.50M  (encrypted)`).
pub fn parse_swapusage(text: &str) -> Option<(u64, u64)> {
    let field = |name: &str| {
        let (_, rest) = text.split_once(&format!("{name} = "))?;
        let word = rest.split_whitespace().next()?;
        let scale = match word.chars().last()? {
            'K' => 1024.0,
            'M' => 1024.0 * 1024.0,
            'G' => 1024.0 * 1024.0 * 1024.0,
            _ => return None,
        };
        let amount: f64 = word[..word.len() - 1].parse().ok()?;
        (amount >= 0.0).then_some((amount * scale) as u64)
    };
    Some((field("total")?, field("used")?))
}
