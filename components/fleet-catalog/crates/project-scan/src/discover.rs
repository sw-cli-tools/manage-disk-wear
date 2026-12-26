//! Find git repositories under the configured roots. A directory
//! holding `.git` (a directory, or a file as in worktrees and
//! submodules) is a repository; the search does not look inside
//! one for more. Symlinks are never followed.

use std::path::{Path, PathBuf};

use catalog_types::ScanConfig;

/// Repositories under every root, sorted, plus the problems met
/// (an unreadable root or directory is reported, not fatal).
pub fn discover(config: &ScanConfig) -> (Vec<PathBuf>, Vec<String>) {
    let mut repos = Vec::new();
    let mut problems = Vec::new();
    let mut stack: Vec<(PathBuf, u32)> = config.roots.iter().map(|r| (r.clone(), 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        if is_repo(&dir) {
            repos.push(dir);
            continue;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                problems.push(format!("cannot read {}: {e}", dir.display()));
                continue;
            }
        };
        if depth >= config.max_depth {
            continue;
        }
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if is_dir && !name.starts_with('.') && !config.skip.contains(&name) {
                stack.push((entry.path(), depth + 1));
            }
        }
    }
    repos.sort();
    repos.dedup();
    (repos, problems)
}

/// Whether `dir` is the top of a git checkout.
fn is_repo(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir.join(".git")).is_ok()
}
