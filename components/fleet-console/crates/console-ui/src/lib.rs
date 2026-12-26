//! The fleet console web UI (`docs/features.md` PRJ-1..4,
//! SYS-1..3). Plain HTML, CSS, and JavaScript under `assets/`,
//! compiled into the binary: no bundler, no `node_modules`, no
//! network needed to serve it. The UI only reads `/api/fleet`.
//!
//! Modules: `assets` (the embedded files by request path).

pub mod assets;

pub use assets::asset;
