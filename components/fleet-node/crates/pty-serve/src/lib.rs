//! Browser terminals for the node manager (`docs/features.md`
//! PTY-1..4). `GET /v1/terminal` upgrades to a WebSocket and
//! attaches a PTY to a tmux session; `GET /v1/sessions` lists the
//! node's tmux sessions with their agents (the session catalog),
//! and `POST /v1/sessions/{name}/agent` declares one session's
//! agent and model. Sessions live in tmux, not here: when the
//! socket closes only the tmux client ends, and whatever runs in
//! the session keeps running.
//!
//! Wire protocol, both directions: binary frames are raw terminal
//! bytes; text frames are small JSON control messages (`hello`,
//! `resize`, `exit`, `error`).
//!
//! Modules: `command` (what to run), `pty` (spawn it on a PTY),
//! `socket` (PTY to WebSocket), `route` (the terminal and session
//! list routes and their access checks), `annotate` (the declare
//! route).

pub mod annotate;
pub mod command;
pub mod pty;
pub mod route;
pub mod socket;

pub use command::Settings;
pub use route::{Terminal, router, same_origin};
