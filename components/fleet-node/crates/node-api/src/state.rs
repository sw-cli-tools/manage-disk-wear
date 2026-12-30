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

/// Everything gathered in one pass over the node. Kept on disk as
/// TOML between runs, so a restarted node answers at once.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
    /// The deletion log of this node's cleanups.
    pub audit_log: Arc<PathBuf>,
    /// Whether build output may be deleted over HTTP.
    pub remote_clean: bool,
    /// This node's model servers.
    pub servers: model_serve::Servers,
    /// This node's model inventory and GPU telemetry.
    pub models: models_api::Models,
    /// The thresholds the status indicators are judged by.
    pub rules: Arc<node_status::Rules>,
    /// The last valid second of the TLS certificate being served,
    /// or why it is not known; `None` without TLS.
    pub cert_not_after: Option<Result<i64, String>>,
    /// Wakes the background scan ahead of its schedule.
    pub rescan: Arc<tokio::sync::Notify>,
    /// This node updating itself (`/v1/update`).
    pub update: self_update::http::Updater,
}

/// Scan the node once. Blocking: call it off the async runtime.
/// Without `sizes` it is the quick pass: checkouts and git state in
/// seconds, no disk usage (rows marked `measuring`).
pub fn gather(config: &NodeConfig, tools: &Tools, sizes: bool) -> Snapshot {
    let (placements, problems) = match sizes {
        true => project_scan::scan(config, &tools.git),
        false => project_scan::scan::scan_quick(config, &tools.git),
    };
    let mut facts = node_facts::collect(config, &tools.df);
    let stamp = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    facts.generated_at = Some(stamp.clone());
    // Keep free space over time for the trend lines, then show
    // the history with this scan's reading in it.
    let history = config.status.as_ref().and_then(|s| s.space_history.clone());
    let history = history.unwrap_or_else(|| "state/space-history.toml".into());
    let kept = node_facts::history::record(&history, &facts.filesystems, &stamp)
        .and_then(|()| node_facts::history::attach(&history, &mut facts.filesystems));
    facts.problems.extend(kept.err());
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

/// The scan kept at `path` by an earlier run, its rows marked
/// `measuring` (their sizes and git state are not fresh); `None`
/// when there is none or it cannot be read.
pub fn restore(path: &std::path::Path) -> Option<Snapshot> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut snapshot: Snapshot = toml::from_str(&text).ok()?;
    for row in &mut snapshot.report.placements {
        row.measuring = true;
    }
    Some(snapshot)
}

/// The snapshot being served, if the first scan has finished.
pub fn current(state: &AppState) -> Option<Arc<Snapshot>> {
    state
        .snapshot
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// The terminal, cleanup and launch routes' views of this node.
/// All follow one rule: a path counts only if it is a checkout the
/// latest scan reports (a terminal may also start in the home
/// directory). After a deletion the background scan is woken, so
/// sizes are current again soon.
pub fn views(
    state: &AppState,
) -> (
    pty_serve::Terminal,
    build_clean::http::Cleaner,
    model_serve::launch::Launcher,
) {
    let scans = state.clone();
    let checkout: pty_serve::route::Checkout = Arc::new(move |path| {
        let snapshot = current(&scans)?;
        let known = snapshot
            .report
            .placements
            .iter()
            .any(|p| p.path == std::path::Path::new(path));
        known.then(|| PathBuf::from(path))
    });
    let rescan = state.rescan.clone();
    let cleaner = build_clean::http::Cleaner {
        node: state.node.clone(),
        remote: state.remote_clean,
        audit_log: state.audit_log.as_ref().clone(),
        checkout: checkout.clone(),
        done: Arc::new(move || rescan.notify_one()),
    };
    let launcher = model_serve::launch::Launcher {
        enabled: state.terminal.enabled,
        agents: state.servers.agents.clone(),
        endpoints: state.servers.endpoints.clone(),
        tmux: state.servers.tmux.clone(),
        checkout: checkout.clone(),
    };
    let terminal = pty_serve::Terminal {
        settings: state.terminal.clone(),
        checkout,
        home: std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from),
    };
    (terminal, cleaner, launcher)
}
