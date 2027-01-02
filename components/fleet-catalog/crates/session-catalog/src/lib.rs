//! The session catalog (`docs/features.md` CAT-3, CAT-4, CAT-7):
//! which agent CLI and which model work in which tmux session of
//! this node.
//!
//! A session's agent is **declared** (by a person in the console,
//! or by the agent itself with `fleetctl declare`) or
//! **detected** (from the foreground process of the session's
//! active pane). Declared values win, field by field. What is
//! neither declared nor detected is absent, never guessed.
//!
//! Declarations are tmux session options (`@fleet_cli`,
//! `@fleet_model`, ...): they live with the session, end with it,
//! and need no state file.
//!
//! Modules: `list` (ask tmux and `ps`, build the session list),
//! `detect` (agent CLI and model from process arguments),
//! `declare` (validate and store a declaration), `command` (the
//! `fleetctl sessions` and `fleetctl declare` subcommands).

pub mod command;
pub mod declare;
pub mod detect;
pub mod list;

pub use declare::Declaration;
pub use list::Tmux;
