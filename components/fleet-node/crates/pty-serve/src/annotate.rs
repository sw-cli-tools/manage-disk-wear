//! `POST /v1/sessions/{name}/agent`: declare what a tmux session
//! runs (CAT-7). The one thing a node manager writes besides a
//! terminal: five tmux options on that session.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use session_catalog::Declaration;

use crate::route::Terminal;

/// Store the declaration in the body on session `name`. Refused
/// unless terminals are enabled on this node: a node that offers
/// no terminals stays read-only.
pub async fn declare(
    State(terminal): State<Terminal>,
    Path(name): Path<String>,
    body: Result<Json<Declaration>, JsonRejection>,
) -> Response {
    let refuse =
        |status: StatusCode, why: String| (status, Json(json!({ "error": why }))).into_response();
    if !terminal.settings.enabled {
        let why = "sessions cannot be declared on this node: set [terminal] enabled = true in its config/node.toml";
        return refuse(StatusCode::FORBIDDEN, why.to_string());
    }
    let declaration = match body {
        Ok(Json(declaration)) => declaration,
        Err(rejection) => return refuse(StatusCode::BAD_REQUEST, rejection.body_text()),
    };
    if let Err(why) = declaration.fields() {
        return refuse(StatusCode::BAD_REQUEST, why);
    }
    let tmux = crate::command::tmux_of(&terminal.settings);
    let stored = tokio::task::spawn_blocking(move || {
        session_catalog::declare::apply(&tmux, &name, &declaration)
    });
    match stored.await {
        Ok(Ok(())) => Json(json!({ "ok": true })).into_response(),
        Ok(Err(why)) => refuse(StatusCode::NOT_FOUND, why),
        Err(_) => refuse(StatusCode::INTERNAL_SERVER_ERROR, "interrupted".to_string()),
    }
}
