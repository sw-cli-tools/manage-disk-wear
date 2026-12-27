//! The model routes over a small model tree.

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use model_inventory::config::{ModelsConfig, Root};
use models_api::{Models, router};
use tower::ServiceExt;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("models-api-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

async fn get(models: &Models, path: &str) -> (StatusCode, serde_json::Value) {
    let request = Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("request");
    let response = router(models.clone())
        .oneshot(request)
        .await
        .expect("answers");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

#[tokio::test]
async fn the_inventory_is_served_and_kept_until_a_refresh_is_asked() {
    let dir = tmp("inventory");
    std::fs::write(dir.join("a.gguf"), vec![b'x'; 2_000]).expect("model");
    let config = ModelsConfig {
        roots: vec![Root {
            path: dir.clone(),
            kind: None,
            max_depth: 8,
        }],
        ..Default::default()
    };
    let models = Models::new(Some(config));
    let (status, first) = get(&models, "/v1/models").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (first["configured"].as_bool(), first["total_bytes"].as_u64()),
        (Some(true), Some(2_000))
    );
    assert_eq!(first["models"][0]["format"], "gguf");

    std::fs::write(dir.join("b.gguf"), vec![b'x'; 500]).expect("second model");
    let (_, kept) = get(&models, "/v1/models").await;
    assert_eq!(kept, first, "the last scan is served");
    let (_, fresh) = get(&models, "/v1/models?refresh=1").await;
    assert_eq!(fresh["models"].as_array().map(Vec::len), Some(2));
    let (_, after) = get(&models, "/v1/models").await;
    assert_eq!(after, fresh);
}

#[tokio::test]
async fn a_node_without_a_models_configuration_says_so() {
    let models = Models::new(None);
    let (status, said) = get(&models, "/v1/models").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(said["configured"], false);
    assert_eq!(said["models"].as_array().map(Vec::len), Some(0));
    // GPU telemetry needs no configuration; whatever this machine
    // has, the answer is well formed.
    let (status, gpu) = get(&models, "/v1/gpu").await;
    assert_eq!(status, StatusCode::OK);
    assert!(gpu["gpus"].is_array(), "{gpu}");
    assert!(
        gpu["source"].is_string() || gpu["unavailable"].is_string(),
        "{gpu}"
    );
}
