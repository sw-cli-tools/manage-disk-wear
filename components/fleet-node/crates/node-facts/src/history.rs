//! Free space over time (`docs/features.md` STA-10). The node
//! manager appends a reading per file system to one TOML file, at
//! most once an hour, and drops readings older than the window.
//! Trend lines are drawn from it, one point a day.

use std::path::Path;

use catalog_types::{FileSystem, TrendPoint};
use chrono::{DateTime, Duration, FixedOffset};
use serde::{Deserialize, Serialize};

/// How long readings are kept, and how far back a trend reaches.
const KEEP_DAYS: i64 = 90;
/// The least time between two stored readings of a file system.
const GAP_MINUTES: i64 = 60;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// One stored reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    /// When it was taken (RFC 3339).
    pub at: String,
    /// The file system's mount point.
    pub mount: String,
    pub free_bytes: u64,
}

/// The history file.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    reading: Vec<Reading>,
}

/// The stored readings, oldest first. No file yet is no readings.
pub fn read(path: &Path) -> Result<Vec<Reading>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read space history {}: {e}", path.display())),
    };
    let stored: Stored = toml::from_str(&text)
        .map_err(|e| format!("cannot parse space history {}: {e}", path.display()))?;
    Ok(stored.reading)
}

/// Add a reading of each file system taken at `now` (RFC 3339),
/// unless its last one is under an hour old; drop readings past
/// the window. The file is replaced whole, by rename.
pub fn record(path: &Path, filesystems: &[FileSystem], now: &str) -> Result<(), String> {
    let stamp = |text: &str| DateTime::parse_from_rfc3339(text).ok();
    let at = stamp(now).ok_or_else(|| format!("{now:?} is not a time"))?;
    let mut readings = read(path)?;
    let before = readings.len();
    readings.retain(|r| stamp(&r.at).is_some_and(|t| at - t <= Duration::days(KEEP_DAYS)));
    let mut changed = readings.len() != before;
    for fs in filesystems {
        let last = readings.iter().rev().find(|r| r.mount == fs.mount_point);
        let recent = last
            .and_then(|r| stamp(&r.at))
            .is_some_and(|t| at - t < Duration::minutes(GAP_MINUTES));
        if !recent {
            readings.push(Reading {
                at: now.to_string(),
                mount: fs.mount_point.clone(),
                free_bytes: fs.free_bytes,
            });
            changed = true;
        }
    }
    if !changed {
        return Ok(());
    }
    let failed = |e: std::io::Error| format!("cannot write space history {}: {e}", path.display());
    let text = toml::to_string(&Stored { reading: readings })
        .map_err(|e| format!("cannot write space history {}: {e}", path.display()))?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    let staged = path.with_extension("toml.tmp");
    std::fs::write(&staged, text).map_err(failed)?;
    std::fs::rename(&staged, path).map_err(failed)
}

/// One point a day, the last of each day, over the window that
/// ends at the newest point. Points whose time cannot be read
/// are left out.
pub fn daily(points: Vec<TrendPoint>) -> Vec<TrendPoint> {
    let stamp = |p: &TrendPoint| DateTime::parse_from_rfc3339(&p.at).ok();
    let mut timed: Vec<(DateTime<FixedOffset>, TrendPoint)> = points
        .into_iter()
        .filter_map(|p| Some((stamp(&p)?, p)))
        .collect();
    timed.sort_by_key(|(at, _)| *at);
    let Some(newest) = timed.last().map(|(at, _)| *at) else {
        return Vec::new();
    };
    let mut kept: Vec<(DateTime<FixedOffset>, TrendPoint)> = Vec::new();
    for (at, point) in timed {
        if newest - at > Duration::days(KEEP_DAYS) {
            continue;
        }
        match kept.last_mut() {
            Some(last) if last.0.date_naive() == at.date_naive() => *last = (at, point),
            _ => kept.push((at, point)),
        }
    }
    kept.into_iter().map(|(_, point)| point).collect()
}

/// Give each file system its free space over time, in GiB, from
/// the history at `path`.
pub fn attach(path: &Path, filesystems: &mut [FileSystem]) -> Result<(), String> {
    let readings = read(path)?;
    for fs in filesystems {
        let own = readings.iter().filter(|r| r.mount == fs.mount_point);
        let points = own.map(|r| TrendPoint {
            at: r.at.clone(),
            value: r.free_bytes as f64 / GIB,
        });
        fs.free_history = daily(points.collect());
    }
    Ok(())
}
