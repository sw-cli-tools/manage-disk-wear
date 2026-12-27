//! Status indicators of a node as it is now (`docs/features.md`
//! STA-18..21, STA-23), added to the ones `node-status` judges
//! from the node's stored facts. It lives in this component
//! because it reads GPU and model server types; the limits come
//! from the same thresholds file.
//!
//! Modules: `host` (memory, swap, load), `gpu` (memory and
//! temperature per GPU), `servers` (model servers that are
//! failing), `cert` (days until the TLS certificate expires),
//! `merge` (all of them, added to a node's status).

pub mod cert;
pub mod gpu;
pub mod host;
pub mod merge;
pub mod servers;

pub use merge::{Now, with};
