//! `POST /api/clean/{node}/plan` and `POST /api/clean/{node}`:
//! build cleanup of one checkout, through the hub; and
//! `POST`/`GET /api/update/{node}`, a node updating itself. The hub only
//! passes the request on: the node that owns the checkout checks
//! everything and does the work.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::routes::Hub;

/// `POST /api/clean/{node}/plan`: the dry run. Sizing a large
/// build tree takes a while, so the node gets a minute.
pub async fn plan(State(hub): State<Hub>, Path(name): Path<String>, body: String) -> Response {
    forward(
        hub,
        name,
        "/v1/clean/plan",
        Some(body),
        Duration::from_secs(60),
    )
    .await
}

/// `POST /api/clean/{node}`: delete. Removing a large build tree
/// takes longer still.
pub async fn clean(State(hub): State<Hub>, Path(name): Path<String>, body: String) -> Response {
    forward(hub, name, "/v1/clean", Some(body), Duration::from_secs(600)).await
}

/// `POST /api/update/{node}`: start the node's update of itself.
/// The node answers at once; the update runs on it for minutes.
pub async fn update(State(hub): State<Hub>, Path(name): Path<String>) -> Response {
    forward(
        hub,
        name,
        "/v1/update",
        Some(String::new()),
        Duration::from_secs(30),
    )
    .await
}

/// `GET /api/update/{node}`: the node's latest update report.
pub async fn update_status(State(hub): State<Hub>, Path(name): Path<String>) -> Response {
    forward(hub, name, "/v1/update", None, Duration::from_secs(30)).await
}

/// Send `body` to `path` on node `name`; the node's answer, or
/// its refusal as a 502 with the reason, comes back.
async fn forward(
    hub: Hub,
    name: String,
    path: &'static str,
    body: Option<String>,
    wait: Duration,
) -> Response {
    let Some(node) = hub.nodes.iter().find(|n| n.name == name).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let asked = tokio::task::spawn_blocking(move || {
        hub_store::pull::send(&node, path, body.as_deref(), wait)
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
