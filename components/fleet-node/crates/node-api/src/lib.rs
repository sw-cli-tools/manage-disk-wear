//! The node manager's HTTP API (`docs/features.md` ARC-1, ARC-4):
//! read-only JSON about one node, answered from a snapshot that a
//! background task refreshes. There are no write endpoints.
//!
//! Modules: `state` (the cached snapshot and how it is gathered),
//! `auth` (bearer token and bind rules), `routes` (the `/v1`
//! router and data endpoints), `meta` (endpoint list and health),
//! `serve` (configuration, listener, refresh loop).

pub mod auth;
pub mod meta;
pub mod routes;
pub mod serve;
pub mod state;

pub use serve::run;
