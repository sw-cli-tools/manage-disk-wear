//! The hub's HTTP routes (`docs/features.md` ARC-2): the fleet
//! view as JSON, and the web UI. Two routers, because they are
//! protected differently: the API carries fleet data and belongs
//! behind the node manager's bearer token; the UI files hold no
//! data and must load before a token can be typed.
//!
//! Modules: `routes` (both routers and their handlers).

pub mod routes;

pub use routes::{api_router, ui_router};
