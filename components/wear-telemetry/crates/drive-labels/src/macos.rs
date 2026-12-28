//! macOS: the volume name from `diskutil info <mount point>`.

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

/// The volume name of what is mounted at `mount`, asked of the
/// `diskutil` program; `None` when it has no name or cannot be
/// asked.
pub fn volume_name(diskutil: &Path, mount: &str) -> Option<String> {
    let output = Command::new(diskutil)
        .arg("info")
        .arg(mount)
        .output()
        .ok()?;
    parse_volume_name(&String::from_utf8_lossy(&output.stdout))
}
