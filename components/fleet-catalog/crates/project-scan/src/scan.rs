//! One `Placement` per repository on this node. A problem with
//! one placement is recorded on its row; the scan goes on.
//!
//! Measuring sizes walks every file of a checkout, which takes
//! minutes on a machine with many Rust build trees; reading git
//! state takes seconds. `scan_quick` does only the second, so a
//! node can answer at once and fill in sizes from `scan` after.

use std::path::Path;

use catalog_types::{NodeConfig, Placement, project_id};

use crate::discover::discover;
use crate::git::git_state;
use crate::usage::measure;

/// Scan this node. Returns the placements, sorted by path, and
/// the problems that belong to no placement (unreadable roots).
pub fn scan(config: &NodeConfig, git: &Path) -> (Vec<Placement>, Vec<String>) {
    let (repos, problems) = discover(&config.scan);
    let placements = repos
        .iter()
        .map(|repo| placement(&config.node.name, repo, git, true))
        .collect();
    (placements, problems)
}

/// Scan this node without measuring sizes: every placement is
/// marked `measuring`, with no usage and no build directories.
pub fn scan_quick(config: &NodeConfig, git: &Path) -> (Vec<Placement>, Vec<String>) {
    let (repos, problems) = discover(&config.scan);
    let placements = repos
        .iter()
        .map(|repo| placement(&config.node.name, repo, git, false))
        .collect();
    (placements, problems)
}

/// Give quick-scan rows the sizes an earlier scan measured for the
/// same path; they stay marked `measuring`, since they are not
/// fresh. A path the earlier scan did not have keeps no sizes.
pub fn carry_sizes(quick: &mut [Placement], earlier: &[Placement]) {
    for row in quick.iter_mut().filter(|row| row.measuring) {
        if let Some(old) = earlier.iter().find(|old| old.path == row.path) {
            row.usage.clone_from(&old.usage);
            row.build_dirs.clone_from(&old.build_dirs);
        }
    }
}

/// Build the catalog row for one repository; `sizes` says whether
/// to measure its disk usage now.
pub fn placement(node: &str, repo: &Path, git: &Path, sizes: bool) -> Placement {
    let mut errors = Vec::new();
    let git = git_state(git, repo).map_err(|e| errors.push(e)).ok();
    let measured = sizes
        .then(|| measure(repo).map_err(|e| errors.push(e)).ok())
        .flatten();
    let (usage, build_dirs) = measured.map_or((None, Vec::new()), |(u, b)| (Some(u), b));
    let saga = saga_read::read(repo)
        .map_err(|e| errors.push(e.to_string()))
        .unwrap_or(None);
    let remote = git.as_ref().and_then(|g| g.remote.as_deref());
    Placement {
        project: project_id(remote, repo),
        node: node.to_string(),
        path: repo.to_path_buf(),
        git,
        usage,
        build_dirs,
        saga,
        errors,
        measuring: !sizes,
    }
}
