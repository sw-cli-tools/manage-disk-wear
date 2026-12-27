//! `GET /api/sessions/{node}`: one node's tmux sessions, through
//! the hub; `POST /api/sessions/{node}/{session}/agent`: declare
//! what one of them runs.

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

/// `GET /api/agents/{node}`: the agent CLIs and model endpoints
/// a session can be launched with on that node.
pub async fn choices(State(hub): State<Hub>, Path(name): Path<String>) -> Response {
    let Some(node) = hub.nodes.iter().find(|n| n.name == name).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let asked = tokio::task::spawn_blocking(move || {
        hub_store::pull::fetch(&node, "/v1/agents", Duration::from_secs(5))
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

/// `POST /api/launch/{node}`: pass a launch request to the node,
/// which checks everything and starts the session.
pub async fn launch(State(hub): State<Hub>, Path(name): Path<String>, body: String) -> Response {
    let Some(node) = hub.nodes.iter().find(|n| n.name == name).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let asked = tokio::task::spawn_blocking(move || {
        let wait = Duration::from_secs(15);
        hub_store::pull::send(&node, "/v1/sessions/launch", Some(&body), wait)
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

/// `POST /api/sessions/{node}/{session}/agent`: pass a
/// declaration on to the node that owns the session. The node
/// checks it; its answer or refusal comes back as it is.
pub async fn declare(
    State(hub): State<Hub>,
    Path((name, session)): Path<(String, String)>,
    body: String,
) -> Response {
    let Some(node) = hub.nodes.iter().find(|n| n.name == name).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // The session name becomes one path segment of the node URL.
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let segment: String = session
        .bytes()
        .map(|b| match char::from(b) {
            c if plain(c) => c.to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    let asked = tokio::task::spawn_blocking(move || {
        let path = format!("/v1/sessions/{segment}/agent");
        hub_store::pull::send(&node, &path, Some(&body), Duration::from_secs(5))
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
