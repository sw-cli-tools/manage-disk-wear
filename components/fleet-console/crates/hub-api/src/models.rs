//! `GET /api/models/{node}` and `GET /api/gpu/{node}`: one
//! node's model inventory and GPU telemetry, through the hub.
//! Both are asked from the node when the browser asks: the
//! inventory is cached on the node, and GPU numbers are only
//! worth showing fresh.

use std::collections::HashMap;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::routes::Hub;

/// `GET /api/models/{node}`: the node's model inventory;
/// `?refresh=1` has the node scan its model roots again. The
/// first scan of a large library takes a while.
pub async fn inventory(
    State(hub): State<Hub>,
    Path(name): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let path = match query.contains_key("refresh") {
        true => "/v1/models?refresh=1",
        false => "/v1/models",
    };
    ask(hub, name, path, Duration::from_secs(120)).await
}

/// `GET /api/gpu/{node}`: the node's GPUs now.
pub async fn gpu(State(hub): State<Hub>, Path(name): Path<String>) -> Response {
    ask(hub, name, "/v1/gpu", Duration::from_secs(10)).await
}

/// Fetch `path` from node `name`; its answer, or the failure as
/// a 502 with the reason, comes back.
async fn ask(hub: Hub, name: String, path: &'static str, wait: Duration) -> Response {
    let Some(node) = hub.nodes.iter().find(|n| n.name == name).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let asked = tokio::task::spawn_blocking(move || hub_store::pull::fetch(&node, path, wait));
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
