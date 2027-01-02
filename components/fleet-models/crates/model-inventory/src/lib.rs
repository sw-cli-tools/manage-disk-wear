//! Inventory of the models downloaded on this node
//! (`docs/features.md` LLM-1, LLM-2): every model under the
//! configured roots with its path, size, modified date, format,
//! and kind. Read-only; symlinks are never followed.
//!
//! A model's kind (coding LLM, TTS, ...) cannot be read from its
//! files, so it is only ever what the configuration declares for
//! a root or a rule; everything else is listed as `unknown`,
//! never dropped and never guessed.
//!
//! Modules: `config` (the `config/models.toml` schema), `entry`
//! (the inventory types), `classify` (format from file names,
//! kind from the configuration), `scan` (walk the roots),
//! `command` (`fleetctl models`).

pub mod classify;
pub mod command;
pub mod config;
pub mod entry;
pub mod scan;

pub use config::ModelsConfig;
pub use entry::{Inventory, Kind, Model};
pub use scan::scan;
