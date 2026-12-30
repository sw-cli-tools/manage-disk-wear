//! Snapshot storage and configuration loading for drive wear
//! telemetry.
//!
//! Modules: `config` (fleet and thresholds TOML schemas),
//! `sample` (one stored reading), `series` (append-only per-drive
//! history with locking and pruning), `index` (the compact store
//! index), `replace` (atomic, readable file replacement).

pub mod config;
pub mod index;
pub mod replace;
pub mod sample;
pub mod series;

pub use config::{FleetConfig, ThresholdsConfig};
pub use sample::{AtaSample, NvmeSample, Sample};
pub use series::StoreError;
