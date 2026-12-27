//! `fleet-launch`: run a program as a child process and stay its
//! parent, forwarding stop signals and passing on its exit status.
//!
//! Modules: `cli` (argument definition and the entry point that
//! `main` calls), `child` (spawn, signal forwarding, exit status).

pub mod child;
pub mod cli;
