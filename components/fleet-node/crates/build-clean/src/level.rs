//! Cleanup levels, smallest loss first, and the types a plan and
//! its outcome are reported in.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// How much of a checkout's Cargo build output to remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    /// Only `incremental/` in each profile: the next build is a
    /// little slower, nothing is recompiled from scratch.
    Incremental,
    /// Everything in each profile except the files Cargo placed
    /// at its top (executables and libraries): the binaries keep
    /// working, the next build of the profile starts from zero.
    KeepBinaries,
    /// Each profile directory whole (`target/debug`, ...).
    Profile,
    /// Each Cargo target directory whole.
    Target,
}

/// One path a plan would remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Absolute path of the file or directory.
    pub path: PathBuf,
    /// Allocated bytes its removal frees. Data that a kept file
    /// still links to is not counted.
    pub bytes: u64,
}

/// What one level would remove from one checkout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// The checkout.
    pub placement: PathBuf,
    /// The level planned.
    pub level: Level,
    /// Sum of the items' bytes.
    pub total_bytes: u64,
    /// Why nothing may be removed right now (a build is running).
    /// A blocked plan is still listed in full.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked: Vec<String>,
    /// The paths that would go, sorted.
    #[serde(default)]
    pub items: Vec<Item>,
    /// Cargo lock files guarding the affected profiles.
    #[serde(skip)]
    pub locks: Vec<PathBuf>,
}

/// What applying a plan did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    /// The checkout.
    pub placement: PathBuf,
    /// The level applied.
    pub level: Level,
    /// Sum of the removed items' bytes.
    pub freed_bytes: u64,
    /// What could not be removed or logged, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// The paths removed.
    #[serde(default)]
    pub removed: Vec<Item>,
}
