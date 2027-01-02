//! On-disk size of a checkout: allocated blocks (what deleting
//! would free), not apparent length, with a hard-linked file
//! counted once. Split into source, `.git`, and build output.
//! Symlinks are measured as links and never followed.

use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use catalog_types::{BuildDir, Usage};

use crate::build::{is_cargo_target, profiles};

/// Inodes already counted, so hard links are not counted twice.
type Seen = HashSet<(u64, u64)>;

/// Measure a checkout: its usage split and its build directories.
pub fn measure(repo: &Path) -> Result<(Usage, Vec<BuildDir>), String> {
    let entries =
        std::fs::read_dir(repo).map_err(|e| format!("cannot read {}: {e}", repo.display()))?;
    let mut seen = Seen::new();
    let mut usage = Usage::default();
    let mut build_dirs = Vec::new();
    let mut stack: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    while let Some(path) = stack.pop() {
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_dir() {
            usage.source_bytes += allocated(&meta, &mut seen);
        } else if path.parent() == Some(repo) && path.ends_with(".git") {
            usage.git_bytes += tree_bytes(&path, &mut seen);
        } else if is_cargo_target(&path) {
            build_dirs.extend(profile_dirs(repo, &path));
            usage.build_bytes += tree_bytes(&path, &mut seen);
        } else {
            usage.source_bytes += allocated(&meta, &mut seen);
            if let Ok(children) = std::fs::read_dir(&path) {
                stack.extend(children.flatten().map(|e| e.path()));
            }
        }
    }
    usage.total_bytes = usage.source_bytes + usage.git_bytes + usage.build_bytes;
    build_dirs.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((usage, build_dirs))
}

/// When the profile directory `dir` was last built: the newest
/// modification time of it, its immediate entries, and its `deps`,
/// `.fingerprint` and `incremental` directories. Reads no deeper.
fn built_at(dir: &Path) -> Option<String> {
    let time = |p: &Path| std::fs::symlink_metadata(p).and_then(|m| m.modified()).ok();
    let entries = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path());
    let inner = ["deps", ".fingerprint", "incremental"].map(|d| dir.join(d));
    let newest = std::iter::once(dir.to_path_buf())
        .chain(entries)
        .chain(inner)
        .filter_map(|p| time(&p))
        .max()?;
    let local: chrono::DateTime<chrono::Local> = newest.into();
    Some(local.to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
}

/// Allocated bytes of everything under `root`, itself included.
pub fn tree_bytes(root: &Path, seen: &mut Seen) -> u64 {
    let mut total = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(path) = stack.pop() {
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        total += allocated(&meta, seen);
        if meta.is_dir()
            && let Ok(children) = std::fs::read_dir(&path)
        {
            stack.extend(children.flatten().map(|e| e.path()));
        }
    }
    total
}

/// Allocated bytes of one entry; zero for an inode seen before.
fn allocated(meta: &std::fs::Metadata, seen: &mut Seen) -> u64 {
    if meta.nlink() > 1 && !meta.is_dir() && !seen.insert((meta.dev(), meta.ino())) {
        return 0;
    }
    meta.blocks() * 512
}

/// The profile directories of one target directory as catalog
/// rows. Each is measured alone: its size is what removing that
/// directory by itself would free at most.
fn profile_dirs(repo: &Path, target: &Path) -> Vec<BuildDir> {
    profiles(target)
        .into_iter()
        .map(|p| BuildDir {
            path: p.path.strip_prefix(repo).unwrap_or(&p.path).to_path_buf(),
            kind: "cargo-profile".to_string(),
            profile: p.profile,
            triple: p.triple,
            bytes: tree_bytes(&p.path, &mut Seen::new()),
            built_at: built_at(&p.path),
        })
        .collect()
}
