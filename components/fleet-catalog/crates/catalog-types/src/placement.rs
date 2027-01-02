//! One placement (a checkout of a project on a node) and the
//! facts the catalog records about it. Fields a scanner could not
//! establish are `None`, never guessed; the reason goes into
//! `Placement::errors`. Also the terminal sessions that run in
//! placements, and the agent and model each one works with.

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
    /// The sizes (`usage`, `build_dirs`) are not measured yet: they
    /// are absent, or carried from an earlier scan, until the full
    /// scan reaches this checkout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub measuring: bool,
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
    /// When it was last built (RFC 3339, local time): the newest
    /// modification time of the directory, the files beside `deps/`
    /// (a build rewrites its binaries) and its `deps`, `.fingerprint`
    /// and `incremental` directories. `None` from an older scanner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_at: Option<String>,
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

/// The coding agent a session runs and the model behind it
/// (CAT-3). Every field is optional: what nobody declared and
/// the node could not detect stays `None`, never guessed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionAgent {
    /// Agent CLI: `claude`, `codex`, `antigravity`, `opencode`, ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli: Option<String>,
    /// Model name as the CLI or its provider calls it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Who serves the model: a cloud provider or a local server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Where the model runs: `cloud`, or the fleet node name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs_on: Option<String>,
    /// Free text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// True when any field was declared by a person or an agent;
    /// false when everything here was detected (CAT-4).
    #[serde(default)]
    pub declared: bool,
}

/// One tmux session of a node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Session name.
    pub name: String,
    /// How many clients are attached now.
    pub attached: u32,
    /// How many windows it has.
    pub windows: u32,
    /// Working directory of its active pane, if tmux knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Foreground command of its active pane, if tmux knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Its agent and model; `None` when nothing is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgent>,
}

/// The answer of `GET /v1/sessions`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionList {
    /// Whether tmux can be run on this node at all.
    pub tmux: bool,
    /// Whether this node serves browser terminals.
    #[serde(default)]
    pub terminals: bool,
    /// Its sessions, by name; empty when no tmux server runs.
    pub sessions: Vec<Session>,
}
