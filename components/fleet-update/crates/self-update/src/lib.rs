//! A node manager updating itself from its checkout: refuse on
//! tracked uncommitted changes, pull only as a fast-forward, build
//! the release `fleetctl`, stage it into a versioned directory
//! beside the running one and swap the `current` symlink
//! atomically. A failed step leaves the running build as it is.
//!
//! Modules: `types` (settings and the report), `steps` (each
//! step, through `git` and `cargo` with explicit arguments), `job`
//! (the steps in order, and the one update a node runs at a time),
//! `http` (`POST` and `GET /v1/update`), `version` (which build runs, and
//! how two builds relate).

pub mod http;
pub mod job;
pub mod steps;
pub mod types;
pub mod version;
