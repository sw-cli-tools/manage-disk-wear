//! The hub routers over prepared state; no network.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use catalog_types::{FleetView, HubNode};
use http_body_util::BodyExt;
use hub_api::{api_router, ui_router};
use hub_store::Fleet;
use tower::ServiceExt;

async fn get(router: axum::Router, path: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let request = Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("request");
    let response = router.oneshot(request).await.expect("answers");
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.expect("body").to_bytes().to_vec();
    (parts.status, parts.headers, bytes)
}

fn fleet() -> Fleet {
    let nodes = ["max", "large12"].map(|name| HubNode {
        name: name.to_string(),
        url: format!("http://{name}:7600"),
        token_file: None,
    });
    Fleet::new("large12", &nodes, vec![])
}

#[tokio::test]
async fn api_serves_the_fleet_view() {
    let (status, _, body) = get(api_router(fleet()), "/api/fleet").await;
    assert_eq!(status, StatusCode::OK);
    let view: FleetView = serde_json::from_slice(&body).expect("FleetView");
    assert_eq!(view.hub, "large12");
    let names: Vec<_> = view.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["large12", "max"]);
    assert!(view.nodes.iter().all(|n| !n.online), "nothing pulled yet");
    assert!(!view.generated_at.is_empty());
}

#[tokio::test]
async fn ui_files_are_served_with_a_strict_content_policy() {
    for (path, kind) in [
        ("/", "text/html"),
        ("/assets/app.js", "text/javascript"),
        ("/assets/app.css", "text/css"),
    ] {
        let (status, headers, body) = get(ui_router(), path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(
            headers["content-type"]
                .to_str()
                .expect("type")
                .starts_with(kind),
            "{path}"
        );
        assert!(
            headers["content-security-policy"]
                .to_str()
                .expect("csp")
                .contains("script-src 'self'")
        );
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert!(!body.is_empty());
    }
}

#[tokio::test]
async fn the_ui_router_has_no_data_and_no_other_files() {
    for path in [
        "/api/fleet",
        "/assets/nope.js",
        "/assets/../Cargo.toml",
        "/index.html",
    ] {
        let (status, _, _) = get(ui_router(), path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    let request = Request::builder()
        .method("POST")
        .uri("/api/fleet")
        .body(Body::empty())
        .expect("request");
    let response = api_router(fleet()).oneshot(request).await.expect("answers");
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}
