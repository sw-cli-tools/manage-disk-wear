//! The node manager's routes for model servers:
//! `GET /v1/servers` (always served) and
//! `POST /v1/servers/{name}/start` and `.../stop`, which need
//! `[control] remote = true` in the models configuration. The
//! caller adds the token check.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;

use crate::status::Servers;

/// The model server routes of a node manager.
pub fn router(servers: Servers) -> Router {
    Router::new()
        .route("/v1/servers", get(servers_now))
        .route("/v1/servers/{name}/{action}", post(control))
        .with_state(servers)
}

/// `GET /v1/servers`: every configured server and its state.
async fn servers_now(State(servers): State<Servers>) -> Response {
    match tokio::task::spawn_blocking(move || crate::list(&servers)).await {
        Ok(list) => Json(list).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST /v1/servers/{name}/start` or `/stop`. The answer is the
/// server list after the change, or `{"error"}` with 403 (not
/// allowed on this node), 404, 409 or 500.
async fn control(
    State(servers): State<Servers>,
    Path((name, action)): Path<(String, String)>,
) -> Response {
    let start = match action.as_str() {
        "start" => true,
        "stop" => false,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    if !servers.remote {
        let why = "starting and stopping model servers over HTTP is off on this node: set [control] remote = true in its models configuration, or run fleetctl server there";
        return refuse(403, why.to_string());
    }
    let done = tokio::task::spawn_blocking(move || {
        crate::command::act(&servers, &name, start).map(|()| crate::list(&servers))
    });
    match done.await {
        Ok(Ok(list)) => Json(list).into_response(),
        Ok(Err((status, why))) => refuse(status, why),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// A refusal with its reason.
fn refuse(status: u16, why: String) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, Json(json!({ "error": why }))).into_response()
}
