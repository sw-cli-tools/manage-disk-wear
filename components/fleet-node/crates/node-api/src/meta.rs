//! The endpoints about the API itself: the endpoint list and the
//! health line. Neither needs a finished scan.

use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::state::{AppState, current};

/// Endpoints, as `GET /v1/` lists them.
const ENDPOINTS: [(&str, &str); 10] = [
    ("/v1/", "this list"),
    (
        "/v1/health",
        "liveness, node name, and age of the served scan",
    ),
    ("/v1/projects", "NodeReport: one row per project checkout"),
    ("/v1/system", "NodeFacts: host, file systems, drive wear"),
    (
        "/v1/sessions",
        "SessionList: tmux sessions and the agent and model of each",
    ),
    (
        "/v1/models",
        "Inventory: downloaded models under the configured roots (?refresh=1 scans now)",
    ),
    (
        "/v1/gpu",
        "GpuFacts: per-GPU load, memory, temperature, power, processes",
    ),
    (
        "/v1/servers",
        "ServerList: the configured model servers and the state of each",
    ),
    (
        "/v1/agents",
        "the agent CLIs and model endpoints a session can be launched with",
    ),
    (
        "/v1/status",
        "NodeStatus: wear, wear rate, time left and free space, each green, yellow, red or gray",
    ),
];

/// What this node lets a client change, by its configuration.
/// A node with none of these enabled is read-only.
const WRITES: [(&str, &str); 5] = [
    ("GET /v1/terminal", "a terminal in a checkout (WebSocket)"),
    (
        "POST /v1/sessions/{name}/agent",
        "declare a tmux session's agent and model",
    ),
    (
        "POST /v1/sessions/launch",
        "start a configured agent CLI in a checkout, in a new tmux session",
    ),
    (
        "POST /v1/clean",
        "delete rebuildable build output of a checkout (POST /v1/clean/plan is the dry run)",
    ),
    (
        "POST /v1/servers/{name}/start, POST /v1/servers/{name}/stop",
        "start or stop a configured model server in its tmux session",
    ),
];

/// `GET /v1/`: what this node manager serves.
pub async fn index(State(state): State<AppState>) -> Response {
    let endpoints: Vec<_> = ENDPOINTS
        .iter()
        .map(|(path, what)| json!({ "path": path, "returns": what }))
        .collect();
    let enabled = [
        state.terminal.enabled,
        state.terminal.enabled,
        state.terminal.enabled,
        state.remote_clean,
        state.servers.remote,
    ];
    let writes: Vec<_> = WRITES
        .iter()
        .zip(enabled)
        .filter(|(_, on)| *on)
        .map(|((route, what), _)| json!({ "route": route, "does": what }))
        .collect();
    Json(json!({
        "node": &*state.node,
        "api": "v1",
        "read_only": writes.is_empty(),
        "endpoints": endpoints,
        "writes": writes,
    }))
    .into_response()
}

/// `GET /v1/status`: the indicators of this node, judged now by
/// its thresholds from the facts of the latest scan. 503 until
/// the first scan ends.
pub async fn status(State(state): State<AppState>) -> Response {
    let Some(snapshot) = current(&state) else {
        let wait = json!({ "error": "the first scan has not finished yet" });
        return (axum::http::StatusCode::SERVICE_UNAVAILABLE, Json(wait)).into_response();
    };
    let clock = chrono::Local::now();
    let now = clock.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    // Drives, space and build output come from the latest scan;
    // memory, load, GPUs and model servers are looked at now.
    let servers = state.servers.clone();
    let looked = tokio::task::spawn_blocking(move || {
        let list = model_serve::status::list(&servers).servers;
        let gpu = gpu_facts::collect(&servers.nvidia_smi);
        (node_facts::host::host_facts(), gpu, list)
    });
    let Ok((host, gpu, list)) = looked.await else {
        return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let stored = node_status::status(&snapshot.facts, Some(&snapshot.report), &state.rules, &now);
    let seen = host_status::Now {
        host: Some(&host),
        gpu: Some(&gpu),
        servers: &list,
        cert_not_after: state.cert_not_after.as_ref(),
        now_unix: clock.timestamp(),
    };
    Json(host_status::with(stored, &seen, &state.rules)).into_response()
}

/// `GET /v1/health`: alive, and when the served scan was made.
pub async fn health(State(state): State<AppState>) -> Response {
    let generated_at = current(&state).and_then(|s| s.report.generated_at.clone());
    Json(json!({
        "node": &*state.node,
        "version": env!("CARGO_PKG_VERSION"),
        "scan_ready": generated_at.is_some(),
        "generated_at": generated_at,
    }))
    .into_response()
}
