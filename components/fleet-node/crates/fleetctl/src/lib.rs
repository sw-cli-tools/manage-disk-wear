//! `fleetctl`: the fleet console's per-node CLI (and, later, its
//! node manager). See `docs/features.md`.
//!
//! Modules: `cli` (argument definition and dispatch), `projects`
//! (the `projects` subcommand), `system` (the `system`
//! subcommand), `clean` (the `clean` subcommand), `format` (TOML/JSON rendering and table helpers).

pub mod clean;
pub mod cli;
pub mod format;
pub mod projects;
pub mod system;
