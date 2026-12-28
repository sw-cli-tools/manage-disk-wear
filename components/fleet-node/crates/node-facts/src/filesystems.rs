//! Mounted file systems with space, from `df -kP` (the POSIX
//! output format, the same on Linux and macOS) plus the mount
//! table for file system types.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use catalog_types::FileSystem;

/// Types that are never storage: listed by `df` on some systems
/// but meaningless in a free-space view.
const PSEUDO: [&str; 4] = ["devtmpfs", "devfs", "efivarfs", "autofs"];

/// File systems of this node, sorted by mount point.
pub fn collect(df: &Path) -> Result<Vec<FileSystem>, String> {
    let output = Command::new(df)
        .arg("-kP")
        .output()
        .map_err(|e| format!("cannot run {}: {e}", df.display()))?;
    // df exits non-zero when one mount is unreadable but still
    // prints the rest; an empty answer is the failure.
    let text = String::from_utf8_lossy(&output.stdout);
    let types = parse_mount_types(&mount_table().unwrap_or_default());
    let mut found = parse_df(&text, &types);
    if found.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("df -kP listed no file systems: {}", stderr.trim()));
    }
    found.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    Ok(found)
}

/// Parse `df -kP` output. Device names and mount points may hold
/// spaces, so each line is read around its `NN%` capacity column.
/// Zero-size and pseudo file systems are left out.
pub fn parse_df(text: &str, types: &HashMap<String, String>) -> Vec<FileSystem> {
    let mut found = Vec::new();
    for line in text.lines().skip(1) {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(cap) = tokens.iter().rposition(|t| t.ends_with('%')) else {
            continue;
        };
        if cap < 4 || cap + 1 >= tokens.len() {
            continue;
        }
        let kib = |i: usize| tokens[i].parse::<u64>().ok().map(|k| k * 1024);
        let (Some(size), Some(used), Some(free)) = (kib(cap - 3), kib(cap - 2), kib(cap - 1))
        else {
            continue;
        };
        let mount_point = tokens[cap + 1..].join(" ");
        let fs_type = types.get(&mount_point).cloned();
        if size == 0 || fs_type.as_deref().is_some_and(|t| PSEUDO.contains(&t)) {
            continue;
        }
        found.push(FileSystem {
            free_history: Vec::new(),
            label: None,
            mount_point,
            device: tokens[..cap - 3].join(" "),
            fs_type,
            size_bytes: size,
            used_bytes: used,
            free_bytes: free,
        });
    }
    found
}

/// Mount point to file system type, from either a Linux
/// `/proc/self/mounts` table (`dev mount type options 0 0`, spaces
/// escaped as `\040`) or macOS `mount` output
/// (`dev on /mount (type, flags)`).
pub fn parse_mount_types(text: &str) -> HashMap<String, String> {
    let mut types = HashMap::new();
    for line in text.lines() {
        if let Some((_, rest)) = line.split_once(" on ")
            && let Some((mount, flags)) = rest.rsplit_once(" (")
        {
            let fs_type = flags.split([',', ')']).next().unwrap_or("").trim();
            types.insert(mount.to_string(), fs_type.to_string());
            continue;
        }
        let mut fields = line.split(' ');
        if let (Some(_), Some(mount), Some(fs_type)) = (fields.next(), fields.next(), fields.next())
        {
            types.insert(mount.replace("\\040", " "), fs_type.to_string());
        }
    }
    types
}

/// The mount table text of this system, when it can be had:
/// `/proc/self/mounts` on Linux, `mount` output elsewhere (macOS).
fn mount_table() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/self/mounts").ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let output = Command::new("mount").output().ok()?;
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}
