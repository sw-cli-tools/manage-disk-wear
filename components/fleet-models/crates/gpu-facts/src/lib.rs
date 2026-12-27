//! GPU telemetry of this node (`docs/features.md` GPU-1): per
//! GPU utilization, memory, temperature, power, and the memory
//! each process holds, from `nvidia-smi` in query mode. A value
//! the driver reports as not available is flagged unsupported,
//! never guessed. Apple silicon has no source here yet (GPU-2,
//! open decision D-4): such a node reports why it has none.
//!
//! Modules: `types` (what is reported), `nvidia` (run and parse
//! `nvidia-smi`), `command` (`fleetctl gpu`).

pub mod command;
pub mod nvidia;
pub mod types;

pub use nvidia::collect;
pub use types::{Gpu, GpuFacts, GpuProcess};
