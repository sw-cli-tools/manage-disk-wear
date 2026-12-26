//! `GET /api/sessions/{node}`: one node's tmux sessions, through
//! the hub.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::routes::Hub;

/// `GET /api/sessions/{node}`: that node's tmux sessions, asked
/// now, not cached: sessions come and go faster than the poll.
pub async fn node_sessions(State(hub): State<Hub>, Path(name): Path<String>) -> Response {
    let Some(node) = hub.nodes.iter().find(|n| n.name == name).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let asked = tokio::task::spawn_blocking(move || {
        hub_store::pull::fetch(&node, "/v1/sessions", Duration::from_secs(5))
    });
    let json = [(header::CONTENT_TYPE, "application/json")];
    match asked.await {
        Ok(Ok(body)) => (json, body).into_response(),
        Ok(Err(why)) => {
            let body = serde_json::json!({ "error": why });
            (StatusCode::BAD_GATEWAY, Json(body)).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
