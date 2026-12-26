//! What a level would remove from a checkout. Planning only
//! reads: it finds the Cargo profile directories the same way the
//! project scan does and sizes what each level would take.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use project_scan::usage::{measure, tree_bytes};

use crate::level::{Item, Level, Plan};

/// Directories of a profile that hold only rebuildable state, in
/// either Cargo layout: older Cargo uses `deps/` and
/// `.fingerprint/`, newer Cargo puts both under `build/`.
const INTERMEDIATE_DIRS: [&str; 5] = ["deps", "build", "incremental", ".fingerprint", "examples"];
/// Top-level profile files that are intermediates, by extension.
const INTERMEDIATE_EXTENSIONS: [&str; 3] = ["d", "rlib", "rmeta"];

/// Plan one level for the checkout at `repo`. Nothing is changed.
pub fn plan(repo: &Path, level: Level) -> Result<Plan, String> {
    let (_, build_dirs) = measure(repo)?;
    let mut paths = BTreeSet::new();
    let mut kept = HashSet::new();
    let mut locks = Vec::new();
    for dir in &build_dirs {
        let profile = repo.join(&dir.path);
        locks.extend(
            crate::lock::LOCK_FILES
                .iter()
                .map(|name| profile.join(name)),
        );
        match level {
            Level::Incremental => drop(paths.insert(profile.join("incremental"))),
            Level::KeepBinaries => paths.extend(intermediates(&profile, &mut kept)),
            Level::Profile => drop(paths.insert(profile)),
            Level::Target => {
                let depth = if dir.triple.is_some() { 2 } else { 1 };
                paths.extend(profile.ancestors().nth(depth).map(Path::to_path_buf));
            }
        }
    }
    let items: Vec<Item> = paths
        .into_iter()
        .filter(|p| removable(p))
        .map(|path| Item {
            bytes: tree_bytes(&path, &mut kept),
            path,
        })
        .collect();
    let blocked = crate::lock::held(&locks);
    Ok(Plan {
        placement: repo.to_path_buf(),
        level,
        total_bytes: items.iter().map(|i| i.bytes).sum(),
        blocked,
        items,
        locks,
    })
}

/// The intermediate entries of one profile directory. Every other
/// top-level file is kept, and its inode is recorded in `kept` so
/// data it shares with `deps/` by hard link is not counted as
/// freed.
fn intermediates(profile: &Path, kept: &mut HashSet<(u64, u64)>) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(profile) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let intermediate = match is_dir {
            true => INTERMEDIATE_DIRS.contains(&name.as_str()),
            false => INTERMEDIATE_EXTENSIONS.contains(&extension),
        };
        if intermediate {
            found.push(path);
        } else if !is_dir {
            tree_bytes(&path, kept);
        }
    }
    found
}

/// Whether `path` exists and is not a symlink. A symlink is never
/// removed or followed: what it points at is not this checkout's.
pub fn removable(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink())
}
