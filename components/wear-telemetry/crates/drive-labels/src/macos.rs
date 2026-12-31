//! macOS: the volume name, and the real drive under an APFS
//! volume, from `diskutil info <mount point>`.

use std::path::Path;
use std::process::Command;

/// The volume name in `diskutil info` text
/// (`   Volume Name:               Macintosh HD`). A volume
/// without one prints `Not applicable (no file system)` or
/// nothing after the colon: that is no name.
pub fn parse_volume_name(text: &str) -> Option<String> {
    let line = text
        .lines()
        .find_map(|l| l.trim_start().strip_prefix("Volume Name:"))?;
    let name = line.trim();
    (!name.is_empty() && !name.starts_with("Not applicable")).then(|| name.to_string())
}

/// The physical stores in `diskutil info` text of an APFS
/// volume (`   APFS Physical Store:       disk0s2`), as device
/// paths (`/dev/disk0s2`). An APFS volume is mounted from a
/// synthesized disk (`disk3s1`); this line says which slice of
/// which real drive holds it. A Fusion Drive has two. Any other
/// volume has none.
pub fn parse_physical_stores(text: &str) -> Vec<String> {
    let stores = text
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("APFS Physical Store:"));
    stores
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("/dev/{s}"))
        .collect()
}

/// What `diskutil info` prints about what is mounted at
/// `mount`; `None` when the program cannot be run.
pub fn info(diskutil: &Path, mount: &str) -> Option<String> {
    let output = Command::new(diskutil)
        .arg("info")
        .arg(mount)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}
