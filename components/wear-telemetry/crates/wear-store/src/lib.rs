//! Snapshot storage and configuration loading for drive wear
//! telemetry.
//!
//! `config` defines the fleet and thresholds TOML schemas and their
//! loaders; the append-only snapshot history lands in Saga 1
//! step 3 (`docs/plan.md`).

pub mod config;

pub use config::{FleetConfig, ThresholdsConfig};
