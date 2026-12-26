//! One `Placement` per repository on this node. A problem with
//! one placement is recorded on its row; the scan goes on.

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
        .map(|repo| placement(&config.node.name, repo, git))
        .collect();
    (placements, problems)
}

/// Build the catalog row for one repository.
pub fn placement(node: &str, repo: &Path, git: &Path) -> Placement {
    let mut errors = Vec::new();
    let git = git_state(git, repo).map_err(|e| errors.push(e)).ok();
    let measured = measure(repo).map_err(|e| errors.push(e)).ok();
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
    }
}
