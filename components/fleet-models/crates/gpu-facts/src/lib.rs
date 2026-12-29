//! GPU telemetry of this node (`docs/features.md` GPU-1): per
//! GPU utilization, memory, temperature, power, and the memory
//! each process holds, from `nvidia-smi` in query mode. A value
//! the driver reports as not available is flagged unsupported,
//! never guessed. Apple silicon has no source here yet (GPU-2,
//! open decision D-4): such a node reports why it has none.
//!
//! Modules: `types` (what is reported), `nvidia` (run and parse
//! `nvidia-smi`), `model_lookup` (screen-scrape the model a GPU
//! process serves, from `/proc`), `command` (`fleetctl gpu`).

pub mod command;
pub mod model_lookup;
pub mod nvidia;
pub mod types;

pub use model_lookup::{Level, walk_model};
pub use nvidia::collect;
pub use types::{Gpu, GpuFacts, GpuProcess};
