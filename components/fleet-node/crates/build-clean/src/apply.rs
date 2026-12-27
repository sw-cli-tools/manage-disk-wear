//! Carry out a plan: remove exactly the paths it lists, under the
//! Cargo build lock, logging each removal. A path that fails is
//! reported and the rest go on. The deletion log gets one
//! `[[deletion]]` TOML table appended per removed path, so the
//! file stays valid TOML and is never rewritten.

use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::level::{Item, Level, Outcome, Plan};
use crate::plan::removable;

/// Apply `plan`, logging to `log` as node `node`. If a build
/// holds the lock, nothing is removed and the reason is the
/// outcome's only problem.
pub fn apply(plan: &Plan, log: &Path, node: &str) -> Outcome {
    let mut outcome = Outcome {
        placement: plan.placement.clone(),
        level: plan.level,
        freed_bytes: 0,
        problems: Vec::new(),
        removed: Vec::new(),
    };
    let _locks = match crate::lock::acquire(&plan.locks) {
        Ok(locks) => locks,
        Err(why) => {
            outcome.problems.push(why);
            return outcome;
        }
    };
    for item in &plan.items {
        match remove(&plan.placement, item) {
            Ok(()) => {
                outcome.freed_bytes += item.bytes;
                outcome.removed.push(item.clone());
                let logged = record(log, node, &plan.placement, plan.level, item);
                outcome.problems.extend(logged.err());
            }
            Err(why) => outcome.problems.push(why),
        }
    }
    outcome
}

/// Remove one planned path. Checked again at the moment of
/// removal: it must still be inside the checkout and must not be
/// a symlink. `remove_dir_all` does not follow symlinks inside.
fn remove(placement: &Path, item: &Item) -> Result<(), String> {
    let path = &item.path;
    if !path.starts_with(placement) || path == placement {
        return Err(format!(
            "refused {}: not inside the checkout",
            path.display()
        ));
    }
    if !removable(path) {
        return Err(format!("refused {}: missing or a symlink", path.display()));
    }
    let removed = match path.is_dir() {
        true => std::fs::remove_dir_all(path),
        false => std::fs::remove_file(path),
    };
    removed.map_err(|e| format!("cannot remove {}: {e}", path.display()))
}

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
