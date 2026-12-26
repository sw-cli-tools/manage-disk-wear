//! TLS for the fleet console. Node managers serve HTTPS with a
//! certificate from a private fleet CA; hubs (and browsers) trust
//! that one CA. Everything is PEM files on disk; nothing here
//! talks to a public CA.
//!
//! Modules: `server` (server configuration from a certificate and
//! key), `client` (client configuration trusting a CA file),
//! `listener` (a TLS listener for `axum::serve`), `issue` (create
//! the fleet CA and per-node certificates).

pub mod client;
pub mod issue;
pub mod listener;
pub mod server;

pub use listener::TlsListener;
