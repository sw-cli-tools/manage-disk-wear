//! The node manager's cleanup routes (CLN-3, CLN-4 over HTTP).
//! `POST /v1/clean/plan` is the dry run and changes nothing.
//! `POST /v1/clean` deletes, and only when all of these hold: the
//! node allows it (`[clean] remote = true`), the path is a
//! checkout the node's scan reports, `confirm` is that
//! checkout's directory name, and no build holds the Cargo lock.
//! The caller adds the token check.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::level::Level;

/// Looks a catalog path up: the directory of a checkout this
/// node reports, or `None` for any other path.
pub type Checkout = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Called after a deletion, so the node can rescan.
pub type Done = Arc<dyn Fn() + Send + Sync>;

/// What the cleanup routes need from the node manager.
#[derive(Clone)]
pub struct Cleaner {
    /// Fleet name of this node, for the deletion log.
    pub node: Arc<str>,
    /// Whether deleting over HTTP is allowed on this node.
    pub remote: bool,
    /// The deletion log.
    pub audit_log: PathBuf,
    /// The only places cleanup may run.
    pub checkout: Checkout,
    /// Called after every deletion.
    pub done: Done,
}

/// Body of both routes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    path: String,
    level: Level,
    #[serde(default)]
    confirm: Option<String>,
}

/// The cleanup routes of a node manager.
pub fn router(cleaner: Cleaner) -> Router {
    Router::new()
        .route("/v1/clean/plan", post(plan))
        .route("/v1/clean", post(clean))
        .with_state(cleaner)
}

/// The checkout an `Ask` names and the plan for it, or the
/// refusal to send.
async fn planned(
    cleaner: &Cleaner,
    body: Result<Json<Ask>, JsonRejection>,
) -> Result<(Ask, crate::Plan), Response> {
    let Json(ask) = body.map_err(|r| refuse(StatusCode::BAD_REQUEST, &r.body_text()))?;
    let Some(repo) = (cleaner.checkout)(&ask.path) else {
        let why = "path is not a checkout this node reports; nothing deleted";
        return Err(refuse(StatusCode::NOT_FOUND, why));
    };
    let level = ask.level;
    match tokio::task::spawn_blocking(move || crate::plan(&repo, level)).await {
        Ok(Ok(plan)) => Ok((ask, plan)),
        Ok(Err(why)) => Err(refuse(StatusCode::BAD_REQUEST, &why)),
        Err(_) => Err(refuse(StatusCode::INTERNAL_SERVER_ERROR, "interrupted")),
    }
}

/// `POST /v1/clean/plan`: what a level would remove. Read-only.
/// The answer also says what a deletion would need: `confirm`
/// (the checkout's directory name) and whether this node allows
/// deleting over HTTP (`remote`).
async fn plan(State(cleaner): State<Cleaner>, body: Result<Json<Ask>, JsonRejection>) -> Response {
    match planned(&cleaner, body).await {
        Ok((_, plan)) => {
            let confirm = plan
                .placement
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            Json(json!({ "plan": plan, "confirm": confirm, "remote": cleaner.remote }))
                .into_response()
        }
        Err(refusal) => refusal,
    }
}

/// `POST /v1/clean`: delete what the plan lists, now.
async fn clean(State(cleaner): State<Cleaner>, body: Result<Json<Ask>, JsonRejection>) -> Response {
    if !cleaner.remote {
        let why = "deleting over HTTP is off on this node: set [clean] remote = true in its config/node.toml, or run fleetctl clean there; nothing deleted";
        return refuse(StatusCode::FORBIDDEN, why);
    }
    let (ask, plan) = match planned(&cleaner, body).await {
        Ok(planned) => planned,
        Err(refusal) => return refusal,
    };
    let name = plan
        .placement
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    if name.is_none() || ask.confirm != name {
        let why = format!(
            "confirm must be the checkout's directory name ({}); nothing deleted",
            name.unwrap_or_default()
        );
        return refuse(StatusCode::BAD_REQUEST, &why);
    }
    if !plan.blocked.is_empty() {
        let why = format!("{}; nothing deleted", plan.blocked.join("; "));
        return refuse(StatusCode::CONFLICT, &why);
    }
    let (log, node) = (cleaner.audit_log.clone(), cleaner.node.clone());
    match tokio::task::spawn_blocking(move || crate::apply(&plan, &log, &node)).await {
        Ok(outcome) => {
            (cleaner.done)();
            Json(outcome).into_response()
        }
        Err(_) => refuse(StatusCode::INTERNAL_SERVER_ERROR, "interrupted"),
    }
}

/// A JSON error answer.
fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
