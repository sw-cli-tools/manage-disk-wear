//! The deletion log: one `[[deletion]]` TOML table appended per
//! removed path, so the file stays valid TOML and is never
//! rewritten.

use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::level::{Item, Level};

/// One logged removal.
#[derive(Debug, Serialize)]
struct Entry<'a> {
    time: String,
    node: &'a str,
    placement: &'a Path,
    level: Level,
    path: &'a Path,
    bytes: u64,
}

/// Append one removal to the log at `log`, creating the file and
/// its directory when missing.
pub fn record(
    log: &Path,
    node: &str,
    placement: &Path,
    level: Level,
    item: &Item,
) -> Result<(), String> {
    let entry = Entry {
        time: chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
        node,
        placement,
        level,
        path: &item.path,
        bytes: item.bytes,
    };
    let body = toml::to_string(&entry).map_err(|e| format!("cannot serialize audit entry: {e}"))?;
    let failed = |e: std::io::Error| format!("cannot write audit log {}: {e}", log.display());
    if let Some(dir) = log.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(failed)?;
    file.write_all(format!("[[deletion]]\n{body}\n").as_bytes())
        .map_err(failed)
}
