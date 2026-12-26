//! The endpoints about the API itself: the endpoint list and the
//! health line. Neither needs a finished scan.

use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::state::{AppState, current};

/// Endpoints, as `GET /v1/` lists them.
const ENDPOINTS: [(&str, &str); 4] = [
    ("/v1/", "this list"),
    (
        "/v1/health",
        "liveness, node name, and age of the served scan",
    ),
    ("/v1/projects", "NodeReport: one row per project checkout"),
    ("/v1/system", "NodeFacts: host, file systems, drive wear"),
];

/// `GET /v1/`: what this node manager serves.
pub async fn index(State(state): State<AppState>) -> Response {
    let endpoints: Vec<_> = ENDPOINTS
        .iter()
        .map(|(path, what)| json!({ "path": path, "returns": what }))
        .collect();
    Json(json!({ "node": &*state.node, "api": "v1", "read_only": true, "endpoints": endpoints }))
        .into_response()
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
