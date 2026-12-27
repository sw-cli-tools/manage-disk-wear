//! The hub's view of the fleet (`docs/features.md` ARC-2, ARC-3,
//! CAT-5). A hub pulls each node manager's read-only API, keeps
//! the latest answer per node, and remembers it across restarts,
//! so a node that is powered down still shows with its last data
//! and the time it was last seen. A hub owns no facts: everything
//! here can be rebuilt by pulling again.
//!
//! Modules: `pull` (one HTTP pull of one node), `store` (the
//! in-memory fleet), `cache` (per-node TOML files), `poll` (the
//! pull-everything pass and its loop), `status` (the fleet's
//! status indicators, with each node's reachability).

pub mod cache;
pub mod poll;
pub mod pull;
pub mod status;
pub mod store;

pub use store::Fleet;
