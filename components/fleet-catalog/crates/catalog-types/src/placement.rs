//! One placement (a checkout of a project on a node) and the
//! facts the catalog records about it. Fields a scanner could not
//! establish are `None`, never guessed; the reason goes into
//! `Placement::errors`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What one node reports about its project checkouts: the answer
/// of `fleetctl projects` and of the node manager's projects
/// endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeReport {
    /// Fleet name of the reporting node.
    pub node: String,
    /// When the scan finished (RFC 3339), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_at: Option<String>,
    /// Problems that belong to no placement (an unreadable root).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// Every placement found, sorted by path.
    #[serde(default)]
    pub placements: Vec<Placement>,
}

/// One checkout of a project: (project, node, path) plus facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    /// Project id (see `project::project_id`).
    pub project: String,
    /// Fleet name of the node holding this checkout.
    pub node: String,
    /// Absolute path of the checkout on that node.
    pub path: PathBuf,
    /// Git facts; `None` when git could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<GitState>,
    /// Disk usage; `None` when the tree could not be walked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// Rebuildable build directories found inside the checkout.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub build_dirs: Vec<BuildDir>,
    /// Agentrail saga and step; `None` without `.agentrail/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saga: Option<SagaStatus>,
    /// Problems met while scanning this placement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// Git facts of a checkout.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitState {
    /// URL of the `origin` remote, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// Checked-out branch; `None` on a detached HEAD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Whether the work tree has uncommitted or untracked changes.
    pub dirty: bool,
    /// Commits ahead of the upstream branch, when one is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead: Option<u32>,
    /// Commits behind the upstream branch, when one is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<u32>,
    /// Committer date of HEAD (ISO 8601); `None` with no commits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_commit: Option<String>,
}

/// On-disk size of a checkout in bytes: allocated blocks, with a
/// hard-linked file counted once. `total = source + git + build`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Everything under the checkout.
    pub total_bytes: u64,
    /// Everything that is neither `.git` nor build output.
    pub source_bytes: u64,
    /// The top-level `.git` directory.
    pub git_bytes: u64,
    /// Build output (reclaimable).
    pub build_bytes: u64,
}

/// One rebuildable build directory inside a checkout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildDir {
    /// Path relative to the checkout (`target/debug`).
    pub path: PathBuf,
    /// What produced it; `cargo-profile` for now.
    pub kind: String,
    /// Cargo profile directory name (`debug`, `release`, ...).
    pub profile: String,
    /// Target triple for `target/<triple>/<profile>` layouts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triple: Option<String>,
    /// On-disk size of this directory in bytes.
    pub bytes: u64,
}

/// Agentrail saga and current step of a checkout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SagaStatus {
    /// Saga name.
    pub name: String,
    /// Saga status as agentrail wrote it (`active`, ...).
    pub status: String,
    /// Number of the current step.
    pub current_step: u32,
    /// Slug of the current step, when its record was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_slug: Option<String>,
    /// Status of the current step, when its record was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_status: Option<String>,
}
