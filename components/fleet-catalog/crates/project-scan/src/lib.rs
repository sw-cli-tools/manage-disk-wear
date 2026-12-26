//! Read-only scan of a node's project checkouts (`docs/features.md`
//! CAT-1, PRJ-5, CLN-1). Nothing here writes to a checkout.
//!
//! Modules: `discover` (find git repositories under the configured
//! roots), `git` (branch, dirty, ahead/behind via the `git`
//! program), `build` (recognize Cargo target and profile
//! directories), `usage` (on-disk size split into source, `.git`,
//! and build output), `scan` (one `Placement` per repository,
//! with its agentrail saga status from the `saga-read` crate).

pub mod build;
pub mod discover;
pub mod git;
pub mod scan;
pub mod usage;

pub use scan::scan;
