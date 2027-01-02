//! The cleanup routes over hand-made build trees: the dry run
//! deletes nothing, and a deletion needs every condition.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use build_clean::http::{Cleaner, router};
use fs2::FileExt;
use http_body_util::BodyExt;
use tower::ServiceExt;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("build-clean-http-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir.canonicalize().expect("tmp dir resolves")
}

fn write(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().expect("has parent")).expect("dirs created");
    std::fs::write(path, vec![b'x'; bytes]).expect("file written");
}

/// `dir/app`: a checkout with a small Cargo target.
fn checkout(dir: &Path) -> PathBuf {
    let repo = dir.join("app");
    write(&repo.join("src/main.rs"), 100);
    write(&repo.join("target/CACHEDIR.TAG"), 10);
    write(&repo.join("target/debug/.cargo-lock"), 0);
    write(&repo.join("target/debug/deps/app-abc"), 300_000);
    write(&repo.join("target/debug/incremental/a/b.o"), 200_000);
    write(&repo.join("target/debug/app"), 50_000);
    repo
}

/// A cleaner that knows only `repo`; `done` counts rescans.
fn cleaner(dir: &Path, repo: &Path, remote: bool, done: Arc<AtomicUsize>) -> Cleaner {
    let known = repo.to_path_buf();
    Cleaner {
        node: Arc::from("testnode"),
        remote,
        audit_log: dir.join("audit.toml"),
        checkout: Arc::new(move |path| (Path::new(path) == known).then(|| known.clone())),
        done: Arc::new(move || {
            done.fetch_add(1, Ordering::SeqCst);
        }),
    }
}

async fn post(cleaner: Cleaner, path: &str, body: String) -> (StatusCode, serde_json::Value) {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .expect("request");
    let response = router(cleaner).oneshot(request).await.expect("answers");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

fn ask(repo: &Path, level: &str, confirm: Option<&str>) -> String {
    serde_json::json!({ "path": repo, "level": level, "confirm": confirm }).to_string()
}

#[tokio::test]
async fn the_plan_route_lists_and_deletes_nothing() {
    let dir = tmp("plan");
    let repo = checkout(&dir);
    let done = Arc::new(AtomicUsize::new(0));
    let (status, said) = post(
        cleaner(&dir, &repo, false, done.clone()),
        "/v1/clean/plan",
        ask(&repo, "keep-binaries", None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(
        (said["confirm"].as_str(), said["remote"].as_bool()),
        (Some("app"), Some(false))
    );
    let items: Vec<&str> = said["plan"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|i| i["path"].as_str())
        .collect();
    assert!(
        items.iter().any(|p| p.ends_with("target/debug/deps")),
        "{items:?}"
    );
    assert!(
        !items.iter().any(|p| p.ends_with("target/debug/app")),
        "the binary stays: {items:?}"
    );
    assert!(
        said["plan"]["total_bytes"]
            .as_u64()
            .is_some_and(|n| n >= 500_000)
    );
    assert!(
        repo.join("target/debug/deps/app-abc").exists(),
        "a plan deletes nothing"
    );
    assert_eq!(done.load(Ordering::SeqCst), 0);

    // Only checkouts the node reports; only known levels and fields.
    let other = dir.join("elsewhere");
    for (body, expected) in [
        (ask(&other, "target", None), StatusCode::NOT_FOUND),
        (
            ask(&repo.join("target"), "target", None),
            StatusCode::NOT_FOUND,
        ),
        (ask(&repo, "everything", None), StatusCode::BAD_REQUEST),
        (
            r#"{"path":"/x","level":"target","force":true}"#.to_string(),
            StatusCode::BAD_REQUEST,
        ),
        ("not json".to_string(), StatusCode::BAD_REQUEST),
    ] {
        let (status, said) = post(
            cleaner(&dir, &repo, true, done.clone()),
            "/v1/clean/plan",
            body.clone(),
        )
        .await;
        assert_eq!(status, expected, "{body}: {said}");
    }
}

#[tokio::test]
async fn deleting_needs_the_node_to_allow_it_the_right_name_and_no_build() {
    let dir = tmp("delete");
    let repo = checkout(&dir);
    let blob = repo.join("target/debug/deps/app-abc");
    let done = Arc::new(AtomicUsize::new(0));
    let try_it = |remote: bool, confirm: Option<&'static str>| {
        post(
            cleaner(&dir, &repo, remote, done.clone()),
            "/v1/clean",
            ask(&repo, "keep-binaries", confirm),
        )
    };

    // The node does not allow it.
    let (status, said) = try_it(false, Some("app")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(
        said["error"]
            .as_str()
            .is_some_and(|why| why.contains("remote = true")),
        "{said}"
    );
    // No confirmation, or the wrong one.
    for confirm in [None, Some("App"), Some("target"), Some("")] {
        let (status, said) = try_it(true, confirm).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{confirm:?}");
        assert!(
            said["error"]
                .as_str()
                .is_some_and(|why| why.contains("(app)")),
            "{said}"
        );
    }
    // A build is running.
    let lock = std::fs::File::open(repo.join("target/debug/.cargo-lock")).expect("lock file");
    lock.lock_exclusive().expect("locked");
    let (status, said) = try_it(true, Some("app")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    fs2::FileExt::unlock(&lock).expect("unlocked");
    // A path outside the catalog, even with everything else right.
    let (status, _) = post(
        cleaner(&dir, &repo, true, done.clone()),
        "/v1/clean",
        ask(&dir, "target", Some("app")),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    assert!(blob.exists(), "nothing was deleted by any refused request");
    assert!(!dir.join("audit.toml").exists());
    assert_eq!(done.load(Ordering::SeqCst), 0);

    // Everything right: deleted, logged, and the node told to rescan.
    let (status, said) = try_it(true, Some("app")).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(
        said["freed_bytes"].as_u64().is_some_and(|n| n >= 500_000),
        "{said}"
    );
    assert!(
        said.get("problems")
            .is_none_or(|p| p.as_array().is_some_and(Vec::is_empty)),
        "{said}"
    );
    assert!(
        !blob.exists()
            && repo.join("target/debug/app").exists()
            && repo.join("src/main.rs").exists()
    );
    let log = std::fs::read_to_string(dir.join("audit.toml")).expect("audit log");
    assert!(
        log.contains("[[deletion]]") && log.contains("testnode") && log.contains("keep-binaries"),
        "{log}"
    );
    assert_eq!(done.load(Ordering::SeqCst), 1);
}
