//! `POST /v1/update` starts this node's update; `GET /v1/update`
//! shows the latest report. Updating over HTTP is off unless the
//! node's `[update]` section sets `remote = true`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use crate::job::Job;
use crate::types::{Report, Settings};

/// What the update routes need.
#[derive(Clone)]
pub struct Updater {
    /// From the node's `[update]` section; `None` without one.
    pub settings: Option<Settings>,
    /// Whether an update may be started over HTTP.
    pub remote: bool,
    /// The node's update job.
    pub job: Job,
    /// Called with the report when an update ends (the node manager
    /// restarts itself after `updated`).
    pub done: Arc<dyn Fn(&Report) + Send + Sync>,
}

/// The exit status a node manager ends with after an update, so
/// its service manager starts the new build (launchd `KeepAlive`,
/// systemd `Restart=on-failure` both restart on it).
pub const RESTART_STATUS: i32 = 75;

impl Updater {
    /// The updater of a running node manager: reports kept in
    /// `file`; after an update that made a new build current the
    /// process exits with `RESTART_STATUS`, a moment later so the
    /// console can read the report first.
    pub fn restarting(settings: Option<Settings>, remote: bool, file: &std::path::Path) -> Self {
        let done: Arc<dyn Fn(&Report) + Send + Sync> = Arc::new(|report: &Report| {
            if report.outcome == crate::types::Outcome::Updated {
                std::thread::sleep(std::time::Duration::from_secs(2));
                std::process::exit(RESTART_STATUS);
            }
        });
        Self {
            settings,
            remote,
            job: Job::kept_in(file),
            done,
        }
    }
}

/// The update routes.
pub fn router(updater: Updater) -> Router {
    Router::new()
        .route("/v1/update", get(status).post(begin))
        .with_state(updater)
}

/// `GET /v1/update`: the latest report, or `{}` before any.
async fn status(State(updater): State<Updater>) -> Response {
    match updater.job.last() {
        Some(report) => Json(report).into_response(),
        None => Json(json!({})).into_response(),
    }
}

/// `POST /v1/update`: start an update; 202 with the running report,
/// 409 while one runs, 403 when updating over HTTP is off.
async fn begin(State(updater): State<Updater>) -> Response {
    let refuse =
        |code: StatusCode, why: &str| (code, Json(json!({ "error": why }))).into_response();
    let Some(settings) = updater.settings.clone() else {
        return refuse(
            StatusCode::NOT_FOUND,
            "this node has no [update] section in its configuration",
        );
    };
    if !updater.remote {
        return refuse(
            StatusCode::FORBIDDEN,
            "updating over HTTP is off on this node; set remote = true in its [update] section",
        );
    }
    let done = updater.done.clone();
    match updater.job.start(settings, move |report| done(report)) {
        Ok(running) => (StatusCode::ACCEPTED, Json(running)).into_response(),
        Err(running) => (StatusCode::CONFLICT, Json(*running)).into_response(),
    }
}
