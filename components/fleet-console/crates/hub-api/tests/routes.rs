//! The hub routers: JSON and UI routes over prepared state, and
//! the terminal relay against a real node terminal (a shell on a
//! PTY) on a loopback port. No real nodes.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{HeaderValue, Request, StatusCode};
use catalog_types::{FleetView, HubNode};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use hub_api::{Hub, api_router, terminal_router, ui_router};
use hub_store::Fleet;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tower::ServiceExt;

const HUB_TOKEN: &str = "0123456789abcdef-hub";
const NODE_TOKEN: &str = "0123456789abcdef-node";

type Client =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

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

fn hub(nodes: Vec<HubNode>) -> Hub {
    Hub {
        fleet: Fleet::new("large12", &nodes, vec![]),
        nodes: nodes.into(),
        rules: Arc::new(node_status::rules::load(None).expect("defaults")),
        token_ok: Arc::new(|given| given == HUB_TOKEN),
    }
}

fn node(name: &str, url: &str, token_file: Option<PathBuf>) -> HubNode {
    HubNode {
        name: name.to_string(),
        url: url.to_string(),
        token_file,
        ca_file: None,
    }
}

fn two_nodes() -> Vec<HubNode> {
    vec![
        node("max", "http://max:7600", None),
        node("large12", "http://large12:7600", None),
    ]
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hub-api-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

/// A node manager's terminal routes (a plain shell, no tmux)
/// behind a check that the caller sent the node's token.
async fn node_manager(home: PathBuf) -> String {
    node_manager_with(home, "/nonexistent/tmux", None).await
}

/// A node manager behind `NODE_TOKEN` using the given tmux.
async fn node_manager_with(home: PathBuf, tmux: &str, socket: Option<String>) -> String {
    let terminal = pty_serve::Terminal {
        settings: Arc::new(pty_serve::Settings {
            enabled: true,
            tmux: tmux.into(),
            tmux_socket: socket,
            shell: "/bin/sh".into(),
        }),
        checkout: Arc::new(|_| None),
        home,
    };
    let guarded = pty_serve::router(terminal).layer(axum::middleware::from_fn(
        |request: axum::extract::Request, next: axum::middleware::Next| async move {
            let sent = request
                .headers()
                .get("authorization")
                .and_then(|v| v.to_str().ok());
            if sent == Some(&format!("Bearer {NODE_TOKEN}")) {
                next.run(request).await
            } else {
                StatusCode::UNAUTHORIZED.into_response()
            }
        },
    ));
    serve(guarded).await
}

async fn serve(router: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let addr = listener.local_addr().expect("addr").to_string();
    tokio::spawn(async move { axum::serve(listener, router).await });
    addr
}

use axum::response::IntoResponse;

async fn read_until(client: &mut Client, needle: &str) -> String {
    let mut seen = String::new();
    let wait = async {
        while let Some(Ok(message)) = client.next().await {
            match message {
                Message::Binary(bytes) => seen.push_str(&String::from_utf8_lossy(&bytes)),
                Message::Text(text) => seen.push_str(text.as_str()),
                _ => {}
            }
            if seen.contains(needle) {
                return;
            }
        }
    };
    let done = tokio::time::timeout(Duration::from_secs(10), wait).await;
    assert!(
        done.is_ok() && seen.contains(needle),
        "wanted {needle:?} in {seen:?}"
    );
    seen
}

async fn say(client: &mut Client, text: &str) {
    client.send(Message::Text(text.into())).await.expect("sent");
}

#[tokio::test]
async fn api_serves_the_fleet_view() {
    let (status, _, body) = get(api_router(hub(two_nodes())), "/api/fleet").await;
    assert_eq!(status, StatusCode::OK);
    let view: FleetView = serde_json::from_slice(&body).expect("FleetView");
    assert_eq!(view.hub, "large12");
    let names: Vec<_> = view.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["large12", "max"]);
    assert!(view.nodes.iter().all(|n| !n.online), "nothing pulled yet");
    assert!(!view.generated_at.is_empty());
}

#[tokio::test]
async fn ui_files_are_served_with_a_content_policy() {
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
        let policy = headers["content-security-policy"].to_str().expect("csp");
        assert!(policy.contains("script-src 'self';") && policy.contains("default-src 'self'"));
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert!(!body.is_empty());
    }
}

#[tokio::test]
async fn the_ui_router_has_no_data_and_no_other_files() {
    for path in [
        "/api/fleet",
        "/api/terminal",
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
    let response = api_router(hub(two_nodes()))
        .oneshot(request)
        .await
        .expect("answers");
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn a_terminal_is_relayed_to_the_node_with_the_nodes_token() {
    let dir = tmp("relay");
    std::fs::write(dir.join("node.token"), format!("{NODE_TOKEN}\n")).expect("token file");
    let node_addr = node_manager(dir.clone()).await;
    let nodes = vec![node(
        "max",
        &format!("http://{node_addr}"),
        Some(dir.join("node.token")),
    )];
    let hub_addr = serve(terminal_router(hub(nodes))).await;
    let url = format!("ws://{hub_addr}/api/terminal?node=max&cols=90&rows=20");

    let (mut client, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("connects");
    say(
        &mut client,
        &format!(r#"{{"type":"auth","token":"{HUB_TOKEN}"}}"#),
    )
    .await;
    let hello = read_until(&mut client, "hello").await;
    assert!(hello.contains(r#""persistent":false"#), "{hello}");

    client
        .send(Message::Binary(
            b"echo relay-$((6*7)); stty size\n".to_vec().into(),
        ))
        .await
        .expect("sent");
    read_until(&mut client, "relay-42").await;
    read_until(&mut client, "20 90").await;
    say(&mut client, r#"{"type":"resize","cols":70,"rows":10}"#).await;
    client
        .send(Message::Binary(b"stty size\n".to_vec().into()))
        .await
        .expect("sent");
    read_until(&mut client, "10 70").await;
}

#[tokio::test]
async fn a_terminal_needs_the_hub_token_first_and_says_why_it_failed() {
    let dir = tmp("auth");
    std::fs::write(dir.join("wrong.token"), "not-the-node-token\n").expect("token file");
    let node_addr = node_manager(dir.clone()).await;
    let nodes = vec![
        node("max", &format!("http://{node_addr}"), None),
        node(
            "stale",
            &format!("http://{node_addr}"),
            Some(dir.join("wrong.token")),
        ),
        node("down", "http://127.0.0.1:9", None),
    ];
    let hub_addr = serve(terminal_router(hub(nodes))).await;
    let ask = |node: &'static str, first: &'static str| {
        let url = format!("ws://{hub_addr}/api/terminal?node={node}");
        async move {
            let (mut client, _) = tokio_tungstenite::connect_async(url)
                .await
                .expect("connects");
            say(&mut client, first).await;
            read_until(&mut client, "error").await
        }
    };
    let good = r#"{"type":"auth","token":"0123456789abcdef-hub"}"#;
    for first in [
        r#"{"type":"auth","token":"wrong"}"#,
        r#"{"type":"auth"}"#,
        r#"{"type":"resize","cols":1,"rows":1}"#,
        "ls",
    ] {
        let said = ask("max", first).await;
        assert!(said.contains("missing or wrong token"), "{first}: {said}");
    }
    // The hub's own token is not the node's: the node refuses.
    assert!(ask("max", good).await.contains("HTTP 401"));
    assert!(ask("stale", good).await.contains("HTTP 401"));
    assert!(ask("down", good).await.contains("down: "));
}

#[tokio::test]
async fn terminal_upgrades_are_refused_for_other_origins_and_unknown_nodes() {
    let hub_addr = serve(terminal_router(hub(two_nodes()))).await;
    let refused = |url: String, origin: Option<&'static str>| async move {
        let mut request = url.into_client_request().expect("request");
        if let Some(origin) = origin {
            request
                .headers_mut()
                .insert("origin", HeaderValue::from_static(origin));
        }
        match tokio_tungstenite::connect_async(request).await {
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                response.status().as_u16()
            }
            other => panic!(
                "expected a refusal, got {:?}",
                other.map(|_| "a connection")
            ),
        }
    };
    let base = format!("ws://{hub_addr}/api/terminal");
    assert_eq!(
        refused(format!("{base}?node=max"), Some("http://evil.example")).await,
        403
    );
    assert_eq!(refused(format!("{base}?node=nope"), None).await, 404);
    assert_eq!(refused(base, None).await, 404);
}

#[tokio::test]
async fn sessions_of_a_node_are_asked_live() {
    let dir = tmp("sessions");
    std::fs::write(dir.join("node.token"), format!("{NODE_TOKEN}\n")).expect("token file");
    let node_addr = node_manager(dir.clone()).await;
    let nodes = vec![
        node(
            "max",
            &format!("http://{node_addr}"),
            Some(dir.join("node.token")),
        ),
        node("down", "http://127.0.0.1:9", None),
    ];
    let router = || api_router(hub(nodes.clone()));
    let (status, _, body) = get(router(), "/api/sessions/max").await;
    assert_eq!(status, StatusCode::OK);
    let list: catalog_types::SessionList = serde_json::from_slice(&body).expect("SessionList");
    assert!(!list.tmux && list.sessions.is_empty());
    let (status, _, body) = get(router(), "/api/sessions/down").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(String::from_utf8_lossy(&body).contains("error"));
    assert_eq!(
        get(router(), "/api/sessions/nope").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn terminals_and_sessions_reach_a_node_over_tls() {
    let dir = tmp("tls");
    std::fs::write(dir.join("node.token"), format!("{NODE_TOKEN}\n")).expect("token file");
    fleet_tls::issue::ca(&dir.join("ca")).expect("CA");
    let (cert, key) = fleet_tls::issue::cert(&dir.join("ca"), "max", &[], &dir).expect("cert");

    // The same guarded node manager as above, behind TLS.
    let terminal = pty_serve::Terminal {
        settings: Arc::new(pty_serve::Settings {
            enabled: true,
            tmux: "/nonexistent/tmux".into(),
            tmux_socket: None,
            shell: "/bin/sh".into(),
        }),
        checkout: Arc::new(|_| None),
        home: dir.clone(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let port = listener.local_addr().expect("addr").port();
    let setup = fleet_tls::server::config(&cert, &key).expect("server config");
    let tls = fleet_tls::TlsListener::new(listener, setup).expect("listener");
    tokio::spawn(async move { axum::serve(tls, pty_serve::router(terminal)).await });

    let trusted = HubNode {
        name: "max".to_string(),
        url: format!("https://127.0.0.1:{port}"),
        token_file: None,
        ca_file: Some(dir.join("ca").join("fleet-ca.crt")),
    };
    let untrusted = HubNode {
        name: "nocafile".to_string(),
        ca_file: None,
        ..trusted.clone()
    };
    let nodes = vec![trusted, untrusted];

    let (status, _, body) = get(api_router(hub(nodes.clone())), "/api/sessions/max").await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let (status, _, _) = get(api_router(hub(nodes.clone())), "/api/sessions/nocafile").await;
    assert_eq!(
        status,
        StatusCode::BAD_GATEWAY,
        "a fleet certificate needs the fleet CA"
    );

    let hub_addr = serve(terminal_router(hub(nodes))).await;
    let auth = format!(r#"{{"type":"auth","token":"{HUB_TOKEN}"}}"#);
    let (mut client, _) =
        tokio_tungstenite::connect_async(format!("ws://{hub_addr}/api/terminal?node=max"))
            .await
            .expect("connects");
    say(&mut client, &auth).await;
    read_until(&mut client, "hello").await;
    client
        .send(Message::Binary(b"echo tls-$((50+5))\n".to_vec().into()))
        .await
        .expect("sent");
    read_until(&mut client, "tls-55").await;

    let (mut client, _) =
        tokio_tungstenite::connect_async(format!("ws://{hub_addr}/api/terminal?node=nocafile"))
            .await
            .expect("connects");
    say(&mut client, &auth).await;
    let said = read_until(&mut client, "error").await;
    assert!(said.contains("nocafile"), "{said}");
}

#[tokio::test]
async fn a_declaration_goes_through_the_hub_to_the_nodes_tmux_session() {
    let dir = tmp("declare");
    std::fs::write(dir.join("node.token"), format!("{NODE_TOKEN}\n")).expect("token file");
    let post = |router: axum::Router, path: &'static str, body: &'static str| async move {
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("request");
        let response = router.oneshot(request).await.expect("answers");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    };
    let declared = r#"{"cli":"codex","model":"gpt-x","provider":"ChatGPT"}"#;

    // A node without tmux: its reason comes back through the hub.
    let no_tmux = node_manager(dir.clone()).await;
    let nodes = vec![node(
        "max",
        &format!("http://{no_tmux}"),
        Some(dir.join("node.token")),
    )];
    let (status, said) = post(
        api_router(hub(nodes.clone())),
        "/api/sessions/max/work/agent",
        declared,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{said}");
    assert!(said.contains("HTTP 404") && said.contains("tmux"), "{said}");
    let (status, _) = post(
        api_router(hub(nodes)),
        "/api/sessions/nope/work/agent",
        declared,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let socket = format!("hub-api-test-{}", std::process::id());
    let tmux = |args: &[&str]| {
        std::process::Command::new("tmux")
            .args(["-L", &socket])
            .args(args)
            .output()
    };
    if !tmux(&[
        "new-session",
        "-d",
        "-s",
        "my work",
        "-c",
        "/",
        "sleep",
        "60",
    ])
    .is_ok_and(|o| o.status.success())
    {
        eprintln!("skipped: no tmux");
        return;
    }
    let with_tmux = node_manager_with(dir.clone(), "tmux", Some(socket.clone())).await;
    let nodes = vec![node(
        "max",
        &format!("http://{with_tmux}"),
        Some(dir.join("node.token")),
    )];
    // The session name has a space: it is escaped on the way.
    let stored = post(
        api_router(hub(nodes.clone())),
        "/api/sessions/max/my%20work/agent",
        declared,
    )
    .await;
    let bad = post(
        api_router(hub(nodes.clone())),
        "/api/sessions/max/my%20work/agent",
        r#"{"model":7}"#,
    )
    .await;
    let (_, _, listed) = get(api_router(hub(nodes)), "/api/sessions/max").await;
    let _ = tmux(&["kill-server"]);

    assert_eq!(stored.0, StatusCode::OK, "{}", stored.1);
    assert_eq!(bad.0, StatusCode::BAD_GATEWAY, "{}", bad.1);
    assert!(bad.1.contains("HTTP 400"), "{}", bad.1);
    let list: catalog_types::SessionList = serde_json::from_slice(&listed).expect("SessionList");
    let agent = list.sessions[0].agent.clone().expect("agent");
    assert_eq!(
        (list.sessions[0].name.as_str(), agent.declared),
        ("my work", true)
    );
    assert_eq!(
        (
            agent.cli.as_deref(),
            agent.model.as_deref(),
            agent.provider.as_deref()
        ),
        (Some("codex"), Some("gpt-x"), Some("ChatGPT"))
    );
}

#[tokio::test]
async fn cleanup_requests_are_passed_to_the_node_that_owns_the_checkout() {
    use axum::routing::post;
    // A stand-in node: echoes a plan request, refuses a deletion.
    let node_router = axum::Router::new()
        .route(
            "/v1/clean/plan",
            post(|headers: axum::http::HeaderMap, body: String| async move {
                let token = headers
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                axum::Json(serde_json::json!({ "got": body, "token": token }))
            }),
        )
        .route(
            "/v1/clean",
            post(|| async {
                (
                    StatusCode::CONFLICT,
                    axum::Json(
                        serde_json::json!({ "error": "a build is running; nothing deleted" }),
                    ),
                )
            }),
        );
    let dir = tmp("clean");
    std::fs::write(dir.join("node.token"), format!("{NODE_TOKEN}\n")).expect("token file");
    let addr = serve(node_router).await;
    let nodes = vec![node(
        "max",
        &format!("http://{addr}"),
        Some(dir.join("node.token")),
    )];
    let post_to = |path: &'static str| {
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(r#"{"path":"/src/app","level":"target"}"#))
            .expect("request");
        let router = api_router(hub(nodes.clone()));
        async move {
            let response = router.oneshot(request).await.expect("answers");
            let status = response.status();
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            (status, String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    let (status, said) = post_to("/api/clean/max/plan").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(
        said.contains("/src/app") && said.contains(&format!("Bearer {NODE_TOKEN}")),
        "{said}"
    );
    // The node's refusal and its reason reach the browser.
    let (status, said) = post_to("/api/clean/max").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        said.contains("HTTP 409") && said.contains("a build is running"),
        "{said}"
    );
    assert_eq!(
        post_to("/api/clean/nope/plan").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(post_to("/api/clean/nope").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn model_and_gpu_requests_are_passed_to_the_node() {
    // A stand-in node: says which path and query it was asked.
    let said = |uri: axum::http::Uri| async move {
        axum::Json(serde_json::json!({ "asked": uri.to_string() }))
    };
    let node_router = axum::Router::new()
        .route("/v1/models", axum::routing::get(said))
        .route("/v1/gpu", axum::routing::get(said));
    let dir = tmp("models");
    std::fs::write(dir.join("node.token"), format!("{NODE_TOKEN}\n")).expect("token file");
    let addr = serve(node_router).await;
    let nodes = vec![
        node(
            "beast48",
            &format!("http://{addr}"),
            Some(dir.join("node.token")),
        ),
        node("gone", "http://127.0.0.1:1", None),
    ];
    let get_from = |path: &'static str| {
        let request = Request::builder()
            .uri(path)
            .body(Body::empty())
            .expect("request");
        let router = api_router(hub(nodes.clone()));
        async move {
            let response = router.oneshot(request).await.expect("answers");
            let status = response.status();
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            (status, String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    let (status, body) = get_from("/api/models/beast48").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("\"/v1/models\""), "{body}");
    let (_, body) = get_from("/api/models/beast48?refresh=1").await;
    assert!(body.contains("/v1/models?refresh=1"), "{body}");
    let (status, body) = get_from("/api/gpu/beast48").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("/v1/gpu"), "{body}");
    // A node that does not answer is a 502 with the reason.
    let (status, body) = get_from("/api/gpu/gone").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(body.contains("error"), "{body}");
    assert_eq!(get_from("/api/models/nope").await.0, StatusCode::NOT_FOUND);
    assert_eq!(get_from("/api/gpu/nope").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn model_server_requests_are_passed_to_the_node() {
    use axum::routing::{get, post};
    let node_router = axum::Router::new()
        .route("/v1/servers", get(|| async { axum::Json(serde_json::json!({ "servers": [] })) }))
        .route(
            "/v1/servers/{name}/{action}",
            post(|axum::extract::Path((name, action)): axum::extract::Path<(String, String)>| async move {
                match name.as_str() {
                    "qwen4" => axum::Json(serde_json::json!({ "did": action })).into_response(),
                    _ => (StatusCode::FORBIDDEN, axum::Json(serde_json::json!({ "error": "off on this node" }))).into_response(),
                }
            }),
        );
    let addr = serve(node_router).await;
    let nodes = vec![node("beast48", &format!("http://{addr}"), None)];
    let ask = |method: &'static str, path: &'static str| {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("request");
        let router = api_router(hub(nodes.clone()));
        async move {
            let response = router.oneshot(request).await.expect("answers");
            let status = response.status();
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            (status, String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    let (status, body) = ask("GET", "/api/servers/beast48").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("servers"));
    let (status, body) = ask("POST", "/api/servers/beast48/qwen4/start").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("\"did\":\"start\""), "{body}");
    assert!(
        ask("POST", "/api/servers/beast48/qwen4/stop")
            .await
            .1
            .contains("stop")
    );
    // The node's refusal and its reason reach the browser.
    let (status, body) = ask("POST", "/api/servers/beast48/other/start").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        body.contains("HTTP 403") && body.contains("off on this node"),
        "{body}"
    );
    // Nothing but start and stop of a plainly named server is passed on.
    for path in [
        "/api/servers/beast48/qwen4/restart",
        "/api/servers/beast48/a%2Fb/start",
        "/api/servers/nope/qwen4/start",
    ] {
        assert_eq!(ask("POST", path).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(
        ask("GET", "/api/servers/nope").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn launch_requests_are_passed_to_the_node() {
    use axum::routing::{get, post};
    let node_router = axum::Router::new()
        .route(
            "/v1/agents",
            get(|| async { axum::Json(serde_json::json!({ "agents": [] })) }),
        )
        .route(
            "/v1/sessions/launch",
            post(|body: String| async move {
                match body.contains("claude") {
                    true => axum::Json(serde_json::json!({ "got": body })).into_response(),
                    false => (
                        StatusCode::CONFLICT,
                        axum::Json(serde_json::json!({ "error": "already exists" })),
                    )
                        .into_response(),
                }
            }),
        );
    let addr = serve(node_router).await;
    let nodes = vec![node("max", &format!("http://{addr}"), None)];
    let ask = |method: &'static str, path: &'static str, body: &'static str| {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::from(body))
            .expect("request");
        let router = api_router(hub(nodes.clone()));
        async move {
            let response = router.oneshot(request).await.expect("answers");
            let status = response.status();
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            (status, String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    let (status, body) = ask("GET", "/api/agents/max", "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("agents"));
    let (status, body) = ask(
        "POST",
        "/api/launch/max",
        r#"{"path":"/src/app","agent":"claude"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("/src/app"), "{body}");
    let (status, body) = ask(
        "POST",
        "/api/launch/max",
        r#"{"path":"/src/app","agent":"codex"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        body.contains("HTTP 409") && body.contains("already exists"),
        "{body}"
    );
    assert_eq!(
        ask("GET", "/api/agents/nope", "").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ask("POST", "/api/launch/nope", "{}").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn api_serves_the_fleet_status() {
    let (status, _, body) = get(api_router(hub(two_nodes())), "/api/status").await;
    assert_eq!(status, StatusCode::OK);
    let fleet: catalog_types::FleetStatus = serde_json::from_slice(&body).expect("FleetStatus");
    assert_eq!(fleet.hub, "large12");
    // Nothing pulled yet: each node is offline and not seen, which
    // is yellow, and nothing else is counted.
    assert_eq!(
        (fleet.red, fleet.yellow, fleet.green, fleet.gray),
        (0, 2, 0, 0)
    );
    assert!(
        fleet
            .nodes
            .iter()
            .all(|n| n.reach.id == "reachability" && n.status.is_none())
    );
}

#[tokio::test]
async fn api_starts_and_follows_a_node_update() {
    use axum::routing::get;
    let node_router = axum::Router::new().route(
        "/v1/update",
        get(|| async {
            axum::Json(serde_json::json!({ "outcome": "running", "steps": ["pulled"] }))
        })
        .post(|| async {
            (
                StatusCode::ACCEPTED,
                axum::Json(serde_json::json!({ "outcome": "running" })),
            )
        }),
    );
    let addr = serve(node_router).await;
    let nodes = vec![node("beast48", &format!("http://{addr}"), None)];
    let call = |method: &'static str, path: &'static str| {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("request");
        let router = api_router(hub(nodes.clone()));
        async move {
            let response = router.oneshot(request).await.expect("answers");
            let status = response.status();
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            (status, String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    let (status, said) = call("POST", "/api/update/beast48").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said.contains("running"), "{said}");
    let (status, said) = call("GET", "/api/update/beast48").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said.contains("pulled"), "{said}");
    assert_eq!(
        call("POST", "/api/update/nope").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn api_says_what_the_hub_runs_and_where_the_code_is() {
    let (status, _, body) = get(api_router(hub(two_nodes())), "/api/about").await;
    assert_eq!(status, StatusCode::OK);
    let about: serde_json::Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(about["hub"], "large12");
    assert_eq!(about["compat"], self_update::version::COMPAT);
    assert_eq!(
        about["repository"],
        "https://github.com/sw-cli-tools/manage-disk-wear"
    );
    // A test binary is no staged build: no build name, but a time.
    assert!(about["build"].is_null());
    assert!(about["built_at"].is_string(), "{about}");
}

#[tokio::test]
async fn history_needs_a_metric_and_a_hub_that_keeps_one() {
    let (status, _, _) = get(
        hub_api::routes::api_router(hub(two_nodes())),
        "/api/history",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, body) = get(
        hub_api::routes::api_router(hub(two_nodes())),
        "/api/history?metric=free_space",
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let file =
        std::env::temp_dir().join(format!("hub-api-history-{}/h.sqlite3", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut with = hub(two_nodes());
    with.fleet = with
        .fleet
        .with_history(hub_history::Recorder::open(&file).expect("open"));
    let (status, _, body) = get(
        hub_api::routes::api_router(with),
        "/api/history?metric=free_space&days=30",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(json["metric"], "free_space");
    assert!(json["series"].as_array().is_some_and(|s| s.is_empty()));
}
