//! The update routes refuse what the node's configuration does not
//! allow; nothing here starts a real update.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use self_update::http::{Updater, router};
use self_update::job::Job;
use self_update::types::Settings;
use tower::ServiceExt;

fn updater(settings: Option<Settings>, remote: bool) -> Updater {
    Updater {
        settings,
        remote,
        job: Job::default(),
        done: Arc::new(|_| {}),
    }
}

fn settings() -> Settings {
    Settings {
        git: PathBuf::from("git"),
        cargo: PathBuf::from("false"),
        repo: PathBuf::from("/nonexistent/repo"),
        install: PathBuf::from("/nonexistent/install"),
    }
}

async fn call(updater: Updater, method: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri("/v1/update")
        .body(Body::empty())
        .expect("request");
    let response = router(updater).oneshot(request).await.expect("answers");
    let status = response.status();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn no_update_section_means_no_update() {
    let (status, body) = call(updater(None, true), "POST").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("[update]"), "{body}");
}

#[tokio::test]
async fn updating_over_http_is_off_unless_the_node_allows_it() {
    let (status, body) = call(updater(Some(settings()), false), "POST").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.contains("remote = true"), "{body}");
}

#[tokio::test]
async fn before_any_update_the_status_is_empty() {
    let (status, body) = call(updater(Some(settings()), true), "GET").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "{}");
}

#[test]
fn a_kept_report_is_shown_after_a_restart() {
    let dir = std::env::temp_dir().join(format!("self-update-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("last-update.toml");
    std::fs::write(&file, "outcome = \"updated\"\nstarted = \"2026-12-30T10:00:00-07:00\"\nnew = \"0.1.0-abc1234\"\nsteps = []\n").expect("written");
    let last = Job::kept_in(&file).last().expect("kept report");
    assert_eq!(last.new.as_deref(), Some("0.1.0-abc1234"));
    assert!(Job::kept_in(&dir.join("absent.toml")).last().is_none());
}
