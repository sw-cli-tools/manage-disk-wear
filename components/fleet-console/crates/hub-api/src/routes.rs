//! `GET /api/fleet` and the UI files. Read-only, like everything
//! a node manager serves.

use axum::extract::State;
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use hub_store::Fleet;

/// What the UI is allowed to load and run: only this hub's own
/// files. No inline script, no other hosts.
const CONTENT_SECURITY_POLICY: &str =
    "default-src 'self'; style-src 'self'; script-src 'self'; frame-ancestors 'none'";

/// The data routes of a hub. The caller puts them behind its
/// token check.
pub fn api_router(fleet: Fleet) -> Router {
    Router::new()
        .route("/api/fleet", get(fleet_view))
        .with_state(fleet)
}

/// The UI file routes; they need no token.
pub fn ui_router() -> Router {
    Router::new()
        .route("/", get(ui_file))
        .route("/assets/{file}", get(ui_file))
}

/// `GET /api/fleet`: every configured node as this hub sees it.
async fn fleet_view(State(fleet): State<Fleet>) -> Response {
    let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    Json(fleet.view(&now)).into_response()
}

/// One embedded UI file, or 404. `no-cache` so a rebuilt hub's
/// files are picked up without a hard reload.
async fn ui_file(uri: Uri) -> Response {
    match console_ui::asset(uri.path()) {
        Some((content_type, content)) => (
            [
                (header::CONTENT_TYPE, content_type),
                (header::CACHE_CONTROL, "no-cache"),
                (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            content,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
