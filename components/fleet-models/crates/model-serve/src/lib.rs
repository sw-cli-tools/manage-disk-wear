//! Model servers of this node (`docs/features.md` LLM-3..5):
//! start and stop each server the models configuration defines,
//! and say how it is doing.
//!
//! A server runs in its own tmux session, `model-<name>`, on the
//! node's tmux server. So it outlives the node manager, its
//! console is an ordinary terminal session, and "is it running"
//! is a question for tmux, not a pid file. The program is given
//! to tmux as an argument array: no shell reads it.
//!
//! It also launches agent sessions: an agent CLI in a checkout,
//! in a new tmux session that carries its declaration (PTY-5).
//!
//! Modules: `launch` (agent sessions), `tmux` (start, stop, and
//! look at the sessions),
//! `status` (the report types and how a state is decided),
//! `http` (the node manager routes), `command` (`fleetctl
//! servers`, `fleetctl server start|stop`).

pub mod command;
pub mod http;
pub mod launch;
pub mod status;
pub mod tmux;

pub use status::{ServerList, ServerStatus, Servers, State, list};
pub use tmux::Tmux;
