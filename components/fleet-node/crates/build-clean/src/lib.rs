//! Removal of rebuildable Cargo build output from one checkout
//! (`docs/features.md` CLN-1..4). Always in two stages: `plan`
//! says what would go and how much it frees, and changes nothing;
//! `apply` removes exactly what a plan lists and logs each
//! removal. Symlinks are never followed, and nothing is removed
//! while a build holds the profile's Cargo lock.
//!
//! Modules: `level` (the cleanup levels and the plan types),
//! `plan` (what a level would remove), `lock` (the Cargo build
//! lock), `apply` (removal and the TOML deletion log), `http`
//! (the node manager's cleanup routes).

pub mod apply;
pub mod http;
pub mod level;
pub mod lock;
pub mod plan;

pub use apply::apply;
pub use level::{Item, Level, Outcome, Plan};
pub use plan::plan;
