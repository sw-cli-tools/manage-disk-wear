//! What one node view says, as readings of tracked metrics.

use std::collections::BTreeMap;

use catalog_types::{DriveWear, FileSystem, NodeView};

const MIB: u64 = 1 << 20;

/// One value of one metric about one subject (a mount, a drive,
/// or `""` for the node).
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub metric: &'static str,
    pub subject: String,
    pub value: i64,
    /// The capacity the value is a share of, in the same unit.
    pub total: Option<i64>,
}

fn r(metric: &'static str, subject: &str, value: i64, total: Option<i64>) -> Reading {
    Reading {
        metric,
        subject: subject.to_string(),
        value,
        total,
    }
}

/// The readings in a node view. An offline node says only that
/// it is offline: its other data is the cache's, not news. While
/// a node is still measuring its checkouts, build output is left
/// out, so a half-measured total is not taken for a drop.
pub fn readings(view: &NodeView) -> Vec<Reading> {
    let mut out = vec![r("online", "", i64::from(view.online), None)];
    if !view.online {
        return out;
    }
    if let Some(facts) = &view.facts {
        let h = &facts.host;
        let mib = |b: u64| (b / MIB) as i64;
        let ram = h.memory_bytes.map(mib);
        if let Some(total) = ram {
            out.push(r("memory_total", "", total, None));
        }
        if let (Some(all), Some(free)) = (h.memory_bytes, h.memory_available_bytes) {
            out.push(r("memory_used", "", mib(all.saturating_sub(free)), ram));
        }
        if let Some(total) = h.swap_total_bytes {
            out.push(r("swap_total", "", mib(total), None));
            out.push(r(
                "swap_used",
                "",
                mib(h.swap_used_bytes.unwrap_or(0)),
                Some(mib(total)),
            ));
        }
        if let Some([one, ..]) = h.load {
            out.push(r("load", "", (one * 100.0).round() as i64, None));
        }
        out.extend(filesystems(&facts.filesystems));
        out.extend(facts.drives.iter().flat_map(drive));
    }
    if let Some(report) = &view.report {
        let ps = &report.placements;
        out.push(r("checkouts", "", ps.len() as i64, None));
        if !ps.iter().any(|p| p.measuring || p.usage.is_none()) {
            let build: u64 = ps
                .iter()
                .filter_map(|p| p.usage.as_ref())
                .map(|u| u.build_bytes)
                .sum();
            out.push(r("build_output", "", (build / MIB) as i64, None));
        }
    }
    out
}

/// Free space and size of the file systems worth a line: no
/// memory-backed or tiny ones, and one mount per volume group
/// (macOS mounts several volumes that share one container and so
/// report the same size and free space: the one holding the most
/// data stands for them).
fn filesystems(all: &[FileSystem]) -> Vec<Reading> {
    let mut by_space: BTreeMap<(u64, u64), &FileSystem> = BTreeMap::new();
    let skip = [
        "tmpfs", "devtmpfs", "devfs", "overlay", "squashfs", "autofs", "ramfs",
    ];
    for fs in all {
        let memory = fs.fs_type.as_deref().is_some_and(|t| skip.contains(&t));
        if memory || fs.size_bytes < 1 << 30 {
            continue;
        }
        let slot = by_space.entry((fs.size_bytes, fs.free_bytes)).or_insert(fs);
        if fs.used_bytes > slot.used_bytes {
            *slot = fs;
        }
    }
    by_space
        .values()
        .flat_map(|fs| {
            let size = (fs.size_bytes / MIB) as i64;
            [
                r(
                    "free_space",
                    &fs.mount_point,
                    (fs.free_bytes / MIB) as i64,
                    Some(size),
                ),
                r("fs_size", &fs.mount_point, size, None),
            ]
        })
        .collect()
}

/// A drive's wear readings, each one the drive reports.
fn drive(d: &DriveWear) -> Vec<Reading> {
    let s = d.device.as_str();
    let tenths = |v: f64| (v * 10.0).round() as i64;
    let mut out = Vec::new();
    if let Some(v) = d.wear_pct {
        out.push(r("wear_used", s, tenths(v), None));
    }
    if let Some(v) = d.spare_pct {
        out.push(r("spare", s, tenths(v), None));
    }
    if let Some(v) = d.written_tb {
        out.push(r("data_written", s, (v * 1000.0).round() as i64, None));
    }
    if let Some(v) = d.media_errors {
        out.push(r("media_errors", s, v as i64, None));
    }
    if let Some(v) = d.power_on_hours {
        out.push(r("power_on_hours", s, v as i64, None));
    }
    if let Some(v) = d.temperature_c {
        out.push(r("drive_temperature", s, tenths(v), None));
    }
    out
}
