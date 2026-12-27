//! `GET /v1/terminal`, `GET /v1/sessions` and the declare route,
//! and the checks made
//! before a terminal starts. The caller adds the token check.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::command::Settings;
use crate::socket::Open;

/// Looks a catalog path up: the directory of a checkout this
/// node reports, or `None` for any other path.
pub type Checkout = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// What the terminal routes need from the node manager.
#[derive(Clone)]
pub struct Terminal {
    /// How this node serves terminals.
    pub settings: Arc<Settings>,
    /// Where a terminal may start, besides `home`.
    pub checkout: Checkout,
    /// Where a terminal without a checkout starts.
    pub home: PathBuf,
}

/// Query of `GET /v1/terminal`.
#[derive(Debug, Deserialize)]
struct OpenQuery {
    session: Option<String>,
    path: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
}

/// The terminal routes of a node manager.
pub fn router(terminal: Terminal) -> Router {
    Router::new()
        .route("/v1/terminal", get(open))
        .route("/v1/sessions", get(sessions))
        .route("/v1/sessions/{name}/agent", post(crate::annotate::declare))
        .with_state(terminal)
}

/// Whether a request comes from a page this server served, or
/// from a program. A browser names the page's origin on every
/// WebSocket upgrade; without this check any web page open in the
/// user's browser could reach a terminal on a loopback server.
pub fn same_origin(headers: &HeaderMap) -> bool {
    let text = |name| {
        headers
            .get(name)
            .and_then(|v: &header::HeaderValue| v.to_str().ok())
    };
    let Some(origin) = text(header::ORIGIN) else {
        return true;
    };
    let authority = origin.split_once("://").map(|(_, rest)| rest);
    match (authority, text(header::HOST)) {
        (Some(authority), Some(host)) => authority.eq_ignore_ascii_case(host),
        _ => false,
    }
}

/// `GET /v1/terminal`: check, then upgrade and start the terminal.
async fn open(
    State(terminal): State<Terminal>,
    headers: HeaderMap,
    Query(query): Query<OpenQuery>,
    upgrade: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    if !terminal.settings.enabled {
        return refuse(
            StatusCode::FORBIDDEN,
            "terminals are disabled on this node: set [terminal] enabled = true in its config/node.toml",
        );
    }
    if !same_origin(&headers) {
        return refuse(
            StatusCode::FORBIDDEN,
            "cross-origin terminal request refused",
        );
    }
    let cwd = match &query.path {
        None => terminal.home.clone(),
        Some(path) => match (terminal.checkout)(path) {
            Some(dir) => dir,
            None => {
                return refuse(
                    StatusCode::NOT_FOUND,
                    "path is not a checkout this node reports",
                );
            }
        },
    };
    let open = Open {
        session: query.session.filter(|s| !s.is_empty()),
        cwd,
        cols: query.cols.unwrap_or(80),
        rows: query.rows.unwrap_or(24),
    };
    let settings = terminal.settings.as_ref().clone();
    match upgrade {
        Ok(upgrade) => upgrade.on_upgrade(move |socket| crate::socket::run(socket, settings, open)),
        Err(rejection) => rejection.into_response(),
    }
}

/// `GET /v1/sessions`: this node's tmux sessions and the agent
/// of each. Read-only, so it is served whether or not terminals
/// are enabled; the answer says which.
async fn sessions(State(terminal): State<Terminal>) -> Response {
    let tmux = crate::command::tmux_of(&terminal.settings);
    let terminals = terminal.settings.enabled;
    match tokio::task::spawn_blocking(move || session_catalog::list::list(&tmux)).await {
        Ok(list) => Json(catalog_types::SessionList { terminals, ..list }).into_response(),
        Err(_) => refuse(
            StatusCode::INTERNAL_SERVER_ERROR,
            "session listing was interrupted",
        ),
    }
}

/// A JSON error answer.
fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
