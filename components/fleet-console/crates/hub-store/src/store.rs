//! The in-memory fleet: one `NodeView` per configured node.
//! A failed pull marks the node offline and keeps its last data.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use catalog_types::{FleetView, HubNode, NodeView};

/// Shared, cloneable handle on the hub's view of the fleet.
#[derive(Debug, Clone)]
pub struct Fleet {
    hub: Arc<str>,
    nodes: Arc<RwLock<BTreeMap<String, NodeView>>>,
    /// Where changes are recorded over time; `None` without a history.
    history: Option<hub_history::Recorder>,
}

impl Fleet {
    /// A fleet of the configured nodes, each starting offline with
    /// whatever the cache remembers of it. Cached nodes that are
    /// no longer configured are dropped; a configured URL wins
    /// over a cached one.
    pub fn new(hub: &str, configured: &[HubNode], cached: Vec<NodeView>) -> Self {
        let mut cached: BTreeMap<String, NodeView> =
            cached.into_iter().map(|v| (v.name.clone(), v)).collect();
        let nodes = configured
            .iter()
            .map(|node| {
                let mut view = cached.remove(&node.name).unwrap_or(NodeView {
                    name: node.name.clone(),
                    url: String::new(),
                    online: false,
                    last_seen: None,
                    error: None,
                    report: None,
                    facts: None,
                    sessions: None,
                    status: None,
                });
                view.url = node.url.clone();
                view.online = false;
                (node.name.clone(), view)
            })
            .collect();
        Self {
            hub: Arc::from(hub),
            nodes: Arc::new(RwLock::new(nodes)),
            history: None,
        }
    }

    /// Record the result of one pull at time `now` (RFC 3339) and
    /// return the node's view after it; `None` for a node this
    /// fleet does not have.
    pub fn record(
        &self,
        name: &str,
        pulled: Result<crate::pull::Pulled, String>,
        now: &str,
    ) -> Option<NodeView> {
        let mut nodes = self.nodes.write().unwrap_or_else(|e| e.into_inner());
        let view = nodes.get_mut(name)?;
        match pulled {
            Ok((report, facts, sessions, status)) => {
                view.online = true;
                view.last_seen = Some(now.to_string());
                view.error = None;
                view.report = Some(report);
                view.facts = Some(facts);
                view.sessions = sessions;
                view.status = status;
            }
            Err(why) => {
                view.online = false;
                view.error = Some(why);
            }
        }
        if let (Some(history), Ok(at)) = (&self.history, chrono::DateTime::parse_from_rfc3339(now))
        {
            // The history is a record, not the fleet: a failed write is
            // reported and the pull still counts.
            if let Err(why) = history.record(view, at.timestamp()) {
                eprintln!("fleetctl: {why}");
            }
        }
        Some(view.clone())
    }

    /// This fleet, recording every pull into `history`.
    pub fn with_history(mut self, history: hub_history::Recorder) -> Self {
        self.history = Some(history);
        self
    }

    /// The history this fleet records into, if any.
    pub fn history(&self) -> Option<&hub_history::Recorder> {
        self.history.as_ref()
    }

    /// The whole fleet at time `now`, nodes in name order.
    pub fn view(&self, now: &str) -> FleetView {
        let nodes = self.nodes.read().unwrap_or_else(|e| e.into_inner());
        FleetView {
            hub: self.hub.to_string(),
            generated_at: now.to_string(),
            nodes: nodes.values().cloned().collect(),
        }
    }
}
