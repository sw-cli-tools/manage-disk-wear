//! What an update needs and what it reports.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Where and with what a node updates itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The `git` program.
    pub git: PathBuf,
    /// The `cargo` program (a service gets no `~/.cargo/bin` on its
    /// `PATH`, so this is usually a full path).
    pub cargo: PathBuf,
    /// The node's checkout of this repository.
    pub repo: PathBuf,
    /// The directory holding the versioned builds and `current`.
    pub install: PathBuf,
}

/// How an update ended, or that it is still going.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// Steps are still running.
    Running,
    /// A new build is current; the node manager must restart to run it.
    Updated,
    /// The latest commit is the build already current.
    Current,
    /// A step failed; `current` was not changed.
    Failed,
}

/// One update, as `fleetctl update` prints it and `/v1/update`
/// serves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// How it ended so far.
    pub outcome: Outcome,
    /// When it started (RFC 3339).
    pub started: String,
    /// When it ended; `None` while running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished: Option<String>,
    /// The build `current` named before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<String>,
    /// The build `current` names now (or would have).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
    /// What was done, in order, one line each.
    #[serde(default)]
    pub steps: Vec<String>,
    /// Why it stopped, when it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Report {
    /// The report for a person: the steps, then how it ended.
    pub fn text(&self) -> String {
        let mut lines: Vec<String> = self.steps.iter().map(|s| format!("  {s}")).collect();
        lines.push(match self.outcome {
            Outcome::Running => "update still running".to_string(),
            Outcome::Updated => format!(
                "updated {} to {}: restart the node manager to run it",
                self.old.as_deref().unwrap_or("(none)"),
                self.new.as_deref().unwrap_or("?")
            ),
            Outcome::Current => format!("already current: {}", self.new.as_deref().unwrap_or("?")),
            Outcome::Failed => format!(
                "not updated: {}",
                self.error.as_deref().unwrap_or("unknown")
            ),
        });
        lines.join("\n")
    }

    /// The exit status of `fleetctl update`: 0 updated or current,
    /// 1 failed or still running.
    pub fn exit_code(&self) -> i32 {
        i32::from(!matches!(self.outcome, Outcome::Updated | Outcome::Current))
    }
}
