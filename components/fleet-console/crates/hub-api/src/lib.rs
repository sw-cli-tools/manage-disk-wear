//! The hub's HTTP routes (`docs/features.md` ARC-2, PTY-1): the
//! fleet view as JSON, a terminal on any node, and the web UI.
//! Three routers, because they are protected differently:
//!
//! - the API carries fleet data and belongs behind the node
//!   manager's bearer-token check;
//! - the terminal is a WebSocket, and a browser cannot put a
//!   header on one, so it checks the token in its first message;
//! - the UI files hold no data and must load before a token can
//!   be typed.
//!
//! Modules: `routes` (the routers, the fleet view, the UI
//! files), `sessions` (a node's tmux sessions), `terminal` (the
//! WebSocket relay to a node), `clean` (build cleanup on a node), `models` (a node's model
//! inventory and GPUs).

pub mod clean;
pub mod models;
pub mod routes;
pub mod sessions;
pub mod terminal;

pub use routes::{Hub, api_router, terminal_router, ui_router};
