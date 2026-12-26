//! `fleetctl`: the fleet console's per-node CLI (and, later, its
//! node manager). See `docs/features.md`.
//!
//! Modules: `cli` (argument definition and dispatch), `projects`
//! (the `projects` subcommand), `format` (human, TOML, and JSON
//! renderings of a node report).

pub mod cli;
pub mod format;
pub mod projects;
