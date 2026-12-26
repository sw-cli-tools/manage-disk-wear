//! What the API serves: one snapshot of this node, gathered by a
//! blocking scan and swapped in whole, so a request never waits
//! on the file system and never sees half a scan.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use catalog_types::{NodeConfig, NodeFacts, NodeReport};

/// External programs the scans run.
#[derive(Debug, Clone)]
pub struct Tools {
    /// The `git` binary.
    pub git: PathBuf,
    /// The `df` binary.
    pub df: PathBuf,
}

/// Everything gathered in one pass over the node.
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// Project checkouts (`/v1/projects`).
    pub report: NodeReport,
    /// The node as a machine (`/v1/system`).
    pub facts: NodeFacts,
}

/// State shared by every request.
#[derive(Clone)]
pub struct AppState {
    /// Fleet name of this node.
    pub node: Arc<str>,
    /// Bearer token clients must send; `None` on loopback-only
    /// servers without one.
    pub token: Option<Arc<str>>,
    /// The latest snapshot; `None` until the first scan ends.
    pub snapshot: Arc<RwLock<Option<Arc<Snapshot>>>>,
    /// How this node serves browser terminals.
    pub terminal: Arc<pty_serve::Settings>,
}

/// Scan the node once. Blocking: call it off the async runtime.
pub fn gather(config: &NodeConfig, tools: &Tools) -> Snapshot {
    let (placements, problems) = project_scan::scan(config, &tools.git);
    let mut facts = node_facts::collect(config, &tools.df);
    let stamp = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    facts.generated_at = Some(stamp.clone());
    Snapshot {
        report: NodeReport {
            node: config.node.name.clone(),
            generated_at: Some(stamp),
            problems,
            placements,
        },
        facts,
    }
}

/// Replace the served snapshot. A poisoned lock (a panic while
/// holding it, which this crate never does) is taken over rather
/// than propagated.
pub fn publish(state: &AppState, snapshot: Snapshot) {
    let mut slot = state.snapshot.write().unwrap_or_else(|e| e.into_inner());
    *slot = Some(Arc::new(snapshot));
}

/// The snapshot being served, if the first scan has finished.
pub fn current(state: &AppState) -> Option<Arc<Snapshot>> {
    state
        .snapshot
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// The terminal routes' view of this node: its settings, and the
/// rule that a terminal may only start in a checkout the latest
/// scan reports (or the home directory).
pub fn terminal(state: &AppState) -> pty_serve::Terminal {
    let scans = state.clone();
    pty_serve::Terminal {
        settings: state.terminal.clone(),
        checkout: Arc::new(move |path| {
            let snapshot = current(&scans)?;
            let known = snapshot
                .report
                .placements
                .iter()
                .any(|p| p.path == std::path::Path::new(path));
            known.then(|| PathBuf::from(path))
        }),
        home: std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from),
    }
}
