//! Status indicators of a node (`docs/features.md` 4.8): each a
//! measured value with a level, green, yellow or red by the
//! thresholds in `config/status.toml`, or gray when it is not
//! measured. Gray is never counted as good.
//!
//! Modules: `rules` (the thresholds file and its overrides),
//! `judge` (a value against its limits), `drives` (wear used,
//! wear rate, time left, spare, health, reading age), `space`
//! (free space per file system), `report` (the node's status,
//! its text form and exit code).

pub mod drives;
pub mod judge;
pub mod report;
pub mod rules;
pub mod space;

pub use report::status;
pub use rules::Rules;
