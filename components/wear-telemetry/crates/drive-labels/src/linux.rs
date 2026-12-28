//! Linux: labels from udev's `/dev/disk/by-label`, and the block
//! devices that make up one drive from `/sys/class/block`.

use std::collections::BTreeMap;
use std::path::Path;

/// Block device name (`sdb1`, `dm-0`) to the label of the file
/// system on it, from a `by-label` directory: one symbolic link
/// per label, named after it, pointing at the device. A missing
/// directory means no labels.
pub fn by_label(dir: &Path) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let target = std::fs::canonicalize(entry.path()).ok();
        let device = target
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str());
        if let (Some(device), Some(name)) = (device, entry.file_name().to_str()) {
            found.insert(device.to_string(), unescape(name));
        }
    }
    found
}

/// A label as its owner wrote it. udev writes every character
/// that is unsafe in a file name as `\xNN` (a space is `\x20`).
pub fn unescape(name: &str) -> String {
    let mut bytes = Vec::with_capacity(name.len());
    let mut rest = name.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let code = (first == b'\\' && tail.first() == Some(&b'x'))
            .then(|| tail.get(1..3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match code {
            Some(byte) => {
                bytes.push(byte);
                rest = &tail[3..];
            }
            None => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The block devices that belong to `drive` (`sda`, `nvme0n1`):
/// the drive itself, its partitions, and whatever is stacked on
/// any of them (an opened LUKS volume, LVM logical volumes), in
/// the order found. `class_block` is `/sys/class/block`.
pub fn members(class_block: &Path, drive: &str) -> Vec<String> {
    let names = |dir: &Path| -> Vec<String> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let mut names: Vec<String> = entries
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        names
    };
    let mut found = vec![drive.to_string()];
    let partitions = names(&class_block.join(drive));
    found.extend(partitions.into_iter().filter(|n| n.starts_with(drive)));
    let mut at = 0;
    // A device stacked on two members is listed once; the list
    // only grows by names not yet in it, so this ends.
    while at < found.len() {
        for holder in names(&class_block.join(&found[at]).join("holders")) {
            if !found.contains(&holder) {
                found.push(holder);
            }
        }
        at += 1;
    }
    found
}

/// The kernel's name of a device path: `/dev/mapper/vg-home` and
/// `/dev/disk/by-id/...` are links to `dm-1` or `sda`. A path
/// that cannot be followed keeps its last part.
pub fn device_name(device: &str) -> Option<String> {
    let resolved =
        std::fs::canonicalize(device).unwrap_or_else(|_| std::path::PathBuf::from(device));
    Some(resolved.file_name()?.to_str()?.to_string())
}
