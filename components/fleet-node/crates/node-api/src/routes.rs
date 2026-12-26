//! The `/v1` router. Every endpoint is a `GET` answered from the
//! cached snapshot; before the first scan finishes the data
//! endpoints answer 503 instead of an empty list that would look
//! like "no projects".

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use crate::state::{AppState, current};

/// Build the router over shared state, with the token check on
/// every route.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/v1/", get(crate::meta::index))
        .route("/v1/health", get(crate::meta::health))
        .route("/v1/projects", get(projects))
        .route("/v1/system", get(system))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::auth::require_token,
        ))
        .with_state(state)
}

/// `GET /v1/projects`: the latest `NodeReport`.
async fn projects(State(state): State<AppState>) -> Response {
    match current(&state) {
        Some(snapshot) => Json(&snapshot.report).into_response(),
        None => not_ready(),
    }
}

/// `GET /v1/system`: the latest `NodeFacts`.
async fn system(State(state): State<AppState>) -> Response {
    match current(&state) {
        Some(snapshot) => Json(&snapshot.facts).into_response(),
        None => not_ready(),
    }
}

/// 503 while the first scan is still running.
fn not_ready() -> Response {
    let body = Json(json!({ "error": "first scan still running; retry shortly" }));
    (StatusCode::SERVICE_UNAVAILABLE, body).into_response()
}
