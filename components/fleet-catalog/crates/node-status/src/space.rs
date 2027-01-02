//! Free space of one file system (STA-4): judged by percent and
//! by bytes, the worse of the two, so a large drive is not red
//! at 4% with 150 GiB free being a real limit, nor a small one
//! green at 20% with 2 GiB.

use std::path::Path;

use catalog_types::{FileSystem, Indicator};

use crate::judge::{judge, measured};
use crate::rules::SpaceLimits;

/// Bytes in a GiB.
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Whether `mount_point` is the root file system: `/`, or on
/// macOS the data volume that holds everything a user writes.
pub fn is_root(mount_point: &str) -> bool {
    mount_point == "/" || mount_point == "/System/Volumes/Data"
}

/// The free-space indicator of `fs`; `None` when its limits say
/// to leave it out. The GiB limits are not applied to a file
/// system smaller than five times the yellow GiB limit: there,
/// percent alone judges.
pub fn indicator(fs: &FileSystem, limits: &SpaceLimits) -> Option<Indicator> {
    // Read-only system images that macOS mounts here are always
    // nearly full and cannot be cleaned (ISSUE-12).
    let image = fs.mount_point.starts_with("/private/var/run/");
    if limits.ignore || image || fs.size_bytes == 0 {
        return None;
    }
    if fs.free_bytes > fs.size_bytes {
        let text = format!(
            "free space ({} bytes) is larger than the file system ({} bytes)",
            fs.free_bytes, fs.size_bytes
        );
        let level = catalog_types::Level::Yellow;
        return Some(measured(
            "unexpected",
            "Unexpected reading",
            &fs.mount_point,
            level,
            1.0,
            text,
        ));
    }
    let free_gib = fs.free_bytes as f64 / GIB;
    let size_gib = fs.size_bytes as f64 / GIB;
    // Percent of what ordinary users can use: used + free leaves
    // out the blocks reserved for root, as `df` does.
    // An APFS volume shares its container's free space with the
    // other volumes, and its own "used" is only its share: the
    // percent free is of the container's size.
    let apfs = fs.fs_type.as_deref() == Some("apfs");
    let own = (fs.used_bytes + fs.free_bytes).max(1);
    let usable = if apfs { fs.size_bytes } else { own } as f64;
    let free_pct = fs.free_bytes as f64 * 100.0 / usable;
    let by_pct = judge(free_pct, limits.pct);
    let by_bytes = (size_gib >= 5.0 * limits.gib.yellow).then(|| judge(free_gib, limits.gib));
    let level = by_bytes.map_or(by_pct, |bytes| bytes.max(by_pct));
    let text = format!(
        "{free_pct:.0}% free ({} of {})",
        gib_text(free_gib),
        gib_text(size_gib)
    );
    let mut made = measured(
        "free-space",
        "Free space",
        &fs.mount_point,
        level,
        free_pct,
        text,
    );
    let pct = format!(
        "yellow at {}% free or less, red at {}%",
        limits.pct.yellow, limits.pct.red
    );
    made.limits = Some(match by_bytes {
        Some(_) => format!(
            "{pct}; or {} GiB, {} GiB",
            limits.gib.yellow, limits.gib.red
        ),
        None => pct,
    });
    made.trend = (fs.free_history.len() >= 2).then(|| catalog_types::Trend {
        unit: "GiB free".to_string(),
        points: fs.free_history.clone(),
    });
    Some(made)
}

/// The mount point of the file system that holds `path`: the
/// longest mount point that is a prefix of it.
pub fn mount_of<'a>(path: &Path, filesystems: &'a [FileSystem]) -> Option<&'a str> {
    let holding = filesystems
        .iter()
        .filter(|fs| path.starts_with(&fs.mount_point));
    holding
        .map(|fs| fs.mount_point.as_str())
        .max_by_key(|mount| mount.len())
}

/// Build output on `fs` as a share of its used space (STA-14):
/// `build_bytes` of the scanned checkouts sit on it.
pub fn build_output(fs: &FileSystem, build_bytes: u64, limits: &SpaceLimits) -> Option<Indicator> {
    if limits.ignore || fs.used_bytes == 0 {
        return None;
    }
    let share = (build_bytes as f64 * 100.0 / fs.used_bytes as f64).min(100.0);
    let text = format!(
        "{share:.0}% of used space is build output ({} of {})",
        gib_text(build_bytes as f64 / GIB),
        gib_text(fs.used_bytes as f64 / GIB)
    );
    let level = judge(share, limits.build);
    let mut made = measured(
        "build-output",
        "Build output",
        &fs.mount_point,
        level,
        share,
        text,
    );
    made.limits = Some(crate::judge::limits_text(limits.build, "% of used space"));
    Some(made)
}

/// A size in GiB as shown.
fn gib_text(gib: f64) -> String {
    if gib >= 1024.0 {
        format!("{:.1} TiB", gib / 1024.0)
    } else if gib >= 10.0 {
        format!("{gib:.0} GiB")
    } else {
        format!("{gib:.1} GiB")
    }
}
