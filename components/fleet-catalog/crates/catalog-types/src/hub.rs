//! The hub side of the catalog (`docs/features.md` ARC-2, ARC-3):
//! which node managers a hub pulls from, and what it serves about
//! them. A hub is a cache: every fact still belongs to its node.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{Indicator, Level, NodeFacts, NodeReport, NodeStatus, SessionList};

/// The `[hub]` section of `config/node.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct HubSection {
    /// Whether this node manager also acts as a hub.
    pub enabled: bool,
    /// Seconds between pulls of every node.
    pub poll_secs: u64,
    /// Where each node's last answer is cached as TOML.
    pub cache_dir: PathBuf,
    /// Least seconds between two cache writes for one node, so a
    /// hub does not add steady writes to its own drive.
    pub cache_write_secs: u64,
    /// The SQLite file of recorded history (HIS-1). `None`: beside
    /// `cache_dir`, as `history.sqlite3`. A hub on another host starts
    /// its own, empty.
    pub history_file: Option<PathBuf>,
    /// The CA certificate that vouches for `https://` nodes: the
    /// fleet CA. `None` trusts the public web CAs instead.
    pub ca_file: Option<PathBuf>,
    /// The node managers to pull, this node included.
    pub nodes: Vec<HubNode>,
}

impl HubSection {
    /// The nodes with the hub-wide `ca_file` filled in wherever a
    /// node does not name its own.
    pub fn trusted_nodes(&self) -> Vec<HubNode> {
        let with_ca = |node: &HubNode| HubNode {
            ca_file: node.ca_file.clone().or_else(|| self.ca_file.clone()),
            ..node.clone()
        };
        self.nodes.iter().map(with_ca).collect()
    }
}

impl Default for HubSection {
    fn default() -> Self {
        Self {
            enabled: false,
            poll_secs: 60,
            cache_dir: PathBuf::from("state/hub"),
            cache_write_secs: 900,
            history_file: None,
            ca_file: None,
            nodes: Vec::new(),
        }
    }
}

/// One node manager a hub pulls from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct HubNode {
    /// Fleet name of the node; also its cache file name.
    pub name: String,
    /// Base URL of its node manager (`http://large12:7600`, or
    /// `https://` when the node serves TLS).
    pub url: String,
    /// File holding the bearer token that node expects.
    #[serde(default)]
    pub token_file: Option<PathBuf>,
    /// CA certificate for this node, if not the hub-wide one.
    #[serde(default)]
    pub ca_file: Option<PathBuf>,
}

/// What a hub knows about one node: its last answer and whether
/// it is answering now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeView {
    /// Fleet name of the node.
    pub name: String,
    /// Base URL the hub pulls it from.
    pub url: String,
    /// Whether the latest pull succeeded.
    pub online: bool,
    /// When a pull last succeeded (RFC 3339); `None` if never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<String>,
    /// Why the latest pull failed; `None` while online.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The node's last project report, possibly from the cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<NodeReport>,
    /// The node's last system facts, possibly from the cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<NodeFacts>,
    /// The node's tmux sessions at the last pull; `None` from a
    /// node manager that does not serve them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sessions: Option<SessionList>,
    /// The node's status indicators at the last pull; `None` from
    /// a node manager that does not serve them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<NodeStatus>,
}

/// One node in the fleet's status (`docs/features.md` STA-6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeStatusView {
    /// Fleet name of the node.
    pub name: String,
    /// Whether the latest pull succeeded.
    pub online: bool,
    /// When a pull last succeeded (RFC 3339); `None` if never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<String>,
    /// The worst level that counts now: of everything while the
    /// node answers, of its reachability alone while it does not.
    pub worst: Level,
    /// Whether the hub reaches the node (STA-11).
    pub reach: Indicator,
    /// Whether the node runs the hub's build; `None` when the hub
    /// does not know its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<Indicator>,
    /// The node's own indicators as last received. While the node
    /// is offline they are its last known levels, as old as
    /// `last_seen`, and are not counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<NodeStatus>,
}

/// The status of the whole fleet: the answer of `/api/status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FleetStatus {
    /// Fleet name of the hub that produced this.
    pub hub: String,
    /// When it was produced (RFC 3339).
    pub generated_at: String,
    /// Indicators at red across the fleet, counting only what is
    /// current.
    pub red: u32,
    /// At yellow.
    pub yellow: u32,
    /// At green.
    pub green: u32,
    /// Not measured.
    pub gray: u32,
    /// Every configured node, worst first.
    pub nodes: Vec<NodeStatusView>,
}

/// The whole fleet as one hub sees it: the answer of `/api/fleet`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FleetView {
    /// Fleet name of the hub that produced this view.
    pub hub: String,
    /// When the view was produced (RFC 3339).
    pub generated_at: String,
    /// Every configured node, by name.
    pub nodes: Vec<NodeView>,
}
