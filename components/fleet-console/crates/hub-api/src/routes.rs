//! The hub's routers, `GET /api/fleet`, and the UI files.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use catalog_types::HubNode;
use hub_store::Fleet;

/// What the UI is allowed to load and run: only this hub's own
/// files, no inline script, no other hosts. Inline styles are
/// allowed because the terminal emulator creates its own style
/// sheets at run time.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'; frame-ancestors 'none'";

/// Decides whether a token typed into the UI is this hub's.
pub type TokenCheck = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// What the hub routes share.
#[derive(Clone)]
pub struct Hub {
    /// The hub's view of the fleet.
    pub fleet: Fleet,
    /// The node managers this hub reaches.
    pub nodes: Arc<[HubNode]>,
    /// The thresholds this hub judges reachability by.
    pub rules: Arc<node_status::Rules>,
    /// The hub's own token rule, for the terminal's first message.
    pub token_ok: TokenCheck,
}

/// The data routes of a hub. The caller puts them behind its
/// token check.
pub fn api_router(hub: Hub) -> Router {
    Router::new()
        .route("/api/fleet", get(fleet_view))
        // `GET /api/status`: the status indicators of every node.
        .route(
            "/api/status",
            get(|State(hub): State<Hub>| async move {
                let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                let view = hub.fleet.view(&now);
                // The hub runs in its checkout; its own build is named by
                // its staged directory. Comparing runs git, so off the
                // async threads.
                let judged = tokio::task::spawn_blocking(move || {
                    let ours =
                        self_update::version::running().map(|build| hub_store::status::HubBuild {
                            build,
                            compat: self_update::version::COMPAT,
                            git: "git".into(),
                            repo: ".".into(),
                        });
                    hub_store::status::fleet_status(&view, &hub.rules, &now, ours.as_ref())
                });
                match judged.await {
                    Ok(status) => Json(status).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            }),
        )
        // `GET /api/about`: what the hub runs (for the console's About):
        // its name, its staged build, when that binary was made, the
        // compatibility number, and where the code is.
        .route(
            "/api/about",
            get(|State(hub): State<Hub>| async move {
                let exe = std::env::current_exe().and_then(std::fs::canonicalize).ok();
                let made = exe
                    .and_then(|p| std::fs::metadata(p).ok())
                    .and_then(|m| m.modified().ok());
                let built_at = made.map(|t| {
                    chrono::DateTime::<chrono::Local>::from(t)
                        .to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
                });
                let build = self_update::version::running();
                let commit = build
                    .as_deref()
                    .and_then(self_update::version::commit_of)
                    .map(str::to_string);
                Json(serde_json::json!({
                    "hub": hub.fleet.view("").hub,
                    "build": build,
                    "commit": commit,
                    "built_at": built_at,
                    "compat": self_update::version::COMPAT,
                    "repository": "https://github.com/sw-cli-tools/manage-disk-wear",
                }))
            }),
        )
        .route("/api/sessions/{node}", get(crate::sessions::node_sessions))
        .route("/api/agents/{node}", get(crate::sessions::choices))
        .route(
            "/api/launch/{node}",
            axum::routing::post(crate::sessions::launch),
        )
        .route("/api/models/{node}", get(crate::models::inventory))
        .route("/api/gpu/{node}", get(crate::models::gpu))
        // `GET /api/history?metric=free_space[&node=max][&days=90]`: the
        // recorded lines of one metric (HIS-1), with capacity, forecast
        // and rate; 400 without a metric, 404 on a hub with no history.
        .route(
            "/api/history",
            get(
                |State(hub): State<Hub>,
                 axum::extract::Query(q): axum::extract::Query<
                    std::collections::HashMap<String, String>,
                >| async move {
                    let Some(metric) = q.get("metric").cloned() else {
                        let body =
                            serde_json::json!({ "error": "name a metric: ?metric=free_space" });
                        return (StatusCode::BAD_REQUEST, Json(body)).into_response();
                    };
                    let Some(history) = hub.fleet.history().cloned() else {
                        let body = serde_json::json!({ "error": "this hub keeps no history" });
                        return (StatusCode::NOT_FOUND, Json(body)).into_response();
                    };
                    let days: i64 = q
                        .get("days")
                        .and_then(|d| d.parse().ok())
                        .unwrap_or(90)
                        .clamp(1, 3650);
                    let node = q.get("node").cloned();
                    let now = chrono::Local::now().timestamp();
                    let read = tokio::task::spawn_blocking(move || {
                        history
                            .graph(&metric, node.as_deref(), now - days * 86_400, now)
                            .map(|s| (metric, s))
                    });
                    match read.await {
                        Ok(Ok((metric, series))) => Json(
                            serde_json::json!({ "metric": metric, "now": now, "series": series }),
                        )
                        .into_response(),
                        Ok(Err(why)) => (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(serde_json::json!({ "error": why })),
                        )
                            .into_response(),
                        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                    }
                },
            ),
        )
        .route("/api/servers/{node}", get(crate::models::servers))
        .route(
            "/api/servers/{node}/{server}/{action}",
            axum::routing::post(crate::models::control),
        )
        .route(
            "/api/clean/{node}/plan",
            axum::routing::post(crate::clean::plan),
        )
        .route(
            "/api/clean/{node}",
            axum::routing::post(crate::clean::clean),
        )
        .route(
            "/api/update/{node}",
            get(crate::clean::update_status).post(crate::clean::update),
        )
        .route(
            "/api/sessions/{node}/{session}/agent",
            axum::routing::post(crate::sessions::declare),
        )
        .with_state(hub)
}

/// The terminal route. It checks the token itself, in the first
/// WebSocket message, so the caller adds no token check.
pub fn terminal_router(hub: Hub) -> Router {
    Router::new()
        .route("/api/terminal", get(crate::terminal::open))
        .with_state(hub)
}

/// The UI file routes; they need no token.
pub fn ui_router() -> Router {
    Router::new()
        .route("/", get(ui_file))
        .route("/assets/{file}", get(ui_file))
}

/// `GET /api/fleet`: every configured node as this hub sees it.
async fn fleet_view(State(hub): State<Hub>) -> Response {
    let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    Json(hub.fleet.view(&now)).into_response()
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
