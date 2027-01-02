//! Read-only agentrail status of a checkout (`docs/features.md`
//! CAT-2): which saga is active and which step it is on. Reads
//! `.agentrail/saga.toml` and the current step's `step.toml`,
//! ignores fields it does not know, and never writes.
//!
//! Modules: `status` (the reader and its error type).

pub mod status;

pub use status::{SagaError, read};
