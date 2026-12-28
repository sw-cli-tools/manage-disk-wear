//! Facts about this node as a machine (`docs/features.md`
//! SYS-1..3, SYS-9). Read-only: runs `df`, `uname`, and on macOS `mount`
//! and `sysctl` with explicit argument arrays, and reads the
//! wear snapshot store that `wearctl` writes.
//!
//! Modules: `host` (OS, CPUs, memory, uptime), `filesystems`
//! (mounted file systems with space), `drives` (latest stored
//! wear reading per drive), `facts` (all of it as `NodeFacts`).

pub mod drives;
pub mod facts;
pub mod filesystems;
pub mod history;
pub mod host;

pub use facts::collect;
