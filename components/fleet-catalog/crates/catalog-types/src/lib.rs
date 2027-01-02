//! Shared types of the fleet catalog (`docs/features.md`): what a
//! node manager reports about its node and what hubs and the UI
//! consume. TOML where state lives, JSON on the wire; both come
//! from the same serde types.
//!
//! Modules: `placement` (one checkout and its facts, and the terminal
//! sessions and agents working in checkouts), `project`
//! (project identity from a git remote), `system` (host, file
//! system, and drive wear facts), `hub` (what a hub pulls and
//! serves), `config` (the per-node
//! `config/node.toml` schema and loader).

pub mod config;
pub mod hub;
pub mod placement;
pub mod project;
pub mod system;

pub use config::{ConfigError, NodeConfig, ScanConfig, ServeSection};
pub use hub::{FleetStatus, FleetView, HubNode, HubSection, NodeStatusView, NodeView};
pub use placement::{
    BuildDir, GitState, NodeReport, Placement, SagaStatus, Session, SessionAgent, SessionList,
    Usage,
};
pub use project::project_id;
pub use system::{
    DriveWear, FileSystem, HostFacts, Indicator, Level, NO_LABEL, NodeFacts, NodeStatus, Trend,
    TrendPoint, label_text,
};
