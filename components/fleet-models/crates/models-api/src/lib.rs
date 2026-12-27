//! The node manager's routes for local models and GPUs:
//! `GET /v1/models` (the model inventory) and `GET /v1/gpu` (GPU
//! telemetry). Both are read-only. The caller adds the token
//! check.
//!
//! Modules: `route` (the state and the two routes).

pub mod route;

pub use route::{Models, load, router};
