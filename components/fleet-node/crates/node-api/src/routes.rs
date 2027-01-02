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

/// Build the node manager's router, with the token check on
/// every route.
pub fn router(state: AppState) -> Router {
    router_with_hub(state, None)
}

/// Build the router of a node manager that may also be a hub.
/// With a hub, the fleet API joins the routes behind the token
/// check; the terminal relay checks the token itself, in its
/// first message; and the web UI files are served without one:
/// they hold no data, and the page must load before a token can
/// be typed.
pub fn router_with_hub(state: AppState, hub: Option<hub_api::Hub>) -> Router {
    let (terminal, cleaner, launcher) = crate::state::views(&state);
    let node = Router::new()
        .route("/v1/", get(crate::meta::index))
        .route("/v1/health", get(crate::meta::health))
        .route("/v1/projects", get(projects))
        .route("/v1/system", get(system))
        .route("/v1/status", get(crate::meta::status))
        .with_state(state.clone())
        .merge(models_api::router(state.models.clone()))
        .merge(model_serve::http::router(state.servers.clone()))
        .merge(model_serve::launch::router(launcher))
        .merge(pty_serve::router(terminal))
        .merge(build_clean::http::router(cleaner))
        .merge(self_update::http::router(state.update.clone()));
    let token_check = axum::middleware::from_fn_with_state(state, crate::auth::require_token);
    match hub {
        Some(hub) => node
            .merge(hub_api::api_router(hub.clone()))
            .layer(token_check)
            .merge(hub_api::terminal_router(hub))
            .merge(hub_api::ui_router()),
        None => node.layer(token_check),
    }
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
