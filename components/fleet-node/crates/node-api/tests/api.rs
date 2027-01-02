//! The API over a router with prepared state (no network), the
//! access rules, and one request through a real loopback socket.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use catalog_types::config::{NodeConfig, NodeSection, ScanConfig};
use catalog_types::{NodeFacts, NodeReport};
use http_body_util::BodyExt;
use node_api::auth::{bind_allowed, load_token, token_matches};
use node_api::routes::{router, router_with_hub};
use node_api::serve::{prepare, serve_on};
use node_api::state::{AppState, Snapshot, Tools, gather, publish, restore};
use tower::ServiceExt;

const TOKEN: &str = "0123456789abcdef-test-token";

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("node-api-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

fn config(root: &Path) -> NodeConfig {
    NodeConfig {
        node: NodeSection {
            name: "testnode".to_string(),
            role: None,
        },
        scan: ScanConfig {
            roots: vec![root.to_path_buf()],
            max_depth: 2,
            skip: vec![],
        },
        wear: None,
        serve: Default::default(),
        clean: Default::default(),
        hub: Default::default(),
        terminal: Default::default(),
        models: None,
        // The history of this test's own root, not of the crate.
        status: Some(catalog_types::config::StatusSection {
            thresholds: None,
            space_history: Some(root.join("space-history.toml")),
        }),
        update: None,
    }
}

fn tools() -> Tools {
    Tools {
        git: PathBuf::from("git"),
        df: PathBuf::from("df"),
    }
}

fn state(token: Option<&str>) -> AppState {
    AppState {
        node: Arc::from("testnode"),
        token: token.map(Arc::from),
        snapshot: Arc::default(),
        terminal: Arc::new(pty_serve::Settings {
            enabled: false,
            tmux: "tmux".into(),
            tmux_socket: None,
            shell: "/bin/sh".into(),
        }),
        audit_log: Arc::new(std::env::temp_dir().join("node-api-test-unused-audit.toml")),
        remote_clean: false,
        models: models_api::Models::default(),
        rules: Arc::new(node_status::rules::load(None).expect("defaults")),
        cert_not_after: None,
        servers: model_serve::Servers::of(
            None,
            model_serve::Tmux {
                program: "tmux".into(),
                socket: None,
            },
        ),
        rescan: Arc::default(),
        update: self_update::http::Updater::restarting(
            None,
            false,
            &std::env::temp_dir().join("node-api-test-unused-update.toml"),
        ),
    }
}

/// State with one scanned snapshot of a root holding one checkout.
fn scanned(name: &str, token: Option<&str>) -> AppState {
    let root = tmp(name);
    std::fs::create_dir_all(root.join("proj/.git")).expect("fake checkout");
    let state = state(token);
    publish(&state, gather(&config(&root), &tools(), true));
    state
}

async fn get(state: AppState, path: &str, auth: Option<&str>) -> (StatusCode, serde_json::Value) {
    let mut request = Request::builder().uri(path);
    if let Some(value) = auth {
        request = request.header("authorization", value);
    }
    let response = router(state)
        .oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("router answers");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn index_lists_every_endpoint() {
    let (status, body) = get(state(None), "/v1/", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["node"], "testnode");
    assert_eq!(body["read_only"], true);
    let paths: Vec<_> = body["endpoints"]
        .as_array()
        .expect("endpoints")
        .iter()
        .map(|e| e["path"].as_str().expect("path").to_string())
        .collect();
    assert_eq!(body["writes"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        paths,
        [
            "/v1/",
            "/v1/health",
            "/v1/projects",
            "/v1/system",
            "/v1/sessions",
            "/v1/models",
            "/v1/gpu",
            "/v1/servers",
            "/v1/agents",
            "/v1/status"
        ]
    );
    // A node that allows changes says which.
    let open = AppState {
        remote_clean: true,
        ..state(None)
    };
    let (_, body) = get(open, "/v1/", None).await;
    assert_eq!(body["read_only"], false);
    assert_eq!(body["writes"][0]["route"], "POST /v1/clean");
    for path in &paths {
        let (status, _) = get(scanned("index", None), path, None).await;
        assert_eq!(status, StatusCode::OK, "{path} is routed");
    }
}

#[tokio::test]
async fn data_endpoints_answer_503_before_the_first_scan() {
    for path in ["/v1/projects", "/v1/system"] {
        let (status, body) = get(state(None), path, None).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert!(
            body["error"]
                .as_str()
                .expect("error")
                .contains("first scan")
        );
    }
    let (status, body) = get(state(None), "/v1/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["scan_ready"], false);
}

#[tokio::test]
async fn projects_and_system_serve_the_shared_types() {
    let state = scanned("types", None);
    let (status, body) = get(state.clone(), "/v1/projects", None).await;
    assert_eq!(status, StatusCode::OK);
    let report: NodeReport = serde_json::from_value(body).expect("NodeReport");
    assert_eq!(report.node, "testnode");
    assert_eq!(report.placements.len(), 1);
    assert_eq!(report.placements[0].project, "local/proj");
    assert!(report.generated_at.is_some());

    let (status, body) = get(state.clone(), "/v1/system", None).await;
    assert_eq!(status, StatusCode::OK);
    let facts: NodeFacts = serde_json::from_value(body).expect("NodeFacts");
    assert_eq!(facts.generated_at, report.generated_at);
    assert!(!facts.filesystems.is_empty());

    let (_, health) = get(state, "/v1/health", None).await;
    assert_eq!(health["scan_ready"], true);
}

#[tokio::test]
async fn there_are_no_write_endpoints() {
    for (method, path) in [
        ("POST", "/v1/projects"),
        ("DELETE", "/v1/system"),
        ("PUT", "/v1/"),
    ] {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("request");
        let response = router(state(None)).oneshot(request).await.expect("answers");
        assert_eq!(
            response.status(),
            StatusCode::METHOD_NOT_ALLOWED,
            "{method} {path}"
        );
    }
    let (status, _) = get(state(None), "/v1/nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn token_is_required_on_every_route_when_configured() {
    let good = format!("Bearer {TOKEN}");
    for path in ["/v1/", "/v1/health", "/v1/projects", "/v1/system"] {
        for bad in [None, Some("Bearer wrong"), Some(TOKEN), Some("Basic abc")] {
            let (status, body) = get(scanned("auth", Some(TOKEN)), path, bad).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path} {bad:?}");
            assert!(body["error"].is_string());
        }
        let (status, _) = get(scanned("auth", Some(TOKEN)), path, Some(&good)).await;
        assert_eq!(status, StatusCode::OK, "{path}");
    }
}

#[test]
fn token_comparison() {
    assert!(token_matches(Some("Bearer abc"), "abc"));
    for given in [
        None,
        Some("Bearer ab"),
        Some("Bearer abcd"),
        Some("bearer abc"),
        Some("abc"),
    ] {
        assert!(!token_matches(given, "abc"), "{given:?}");
    }
}

#[test]
fn without_a_token_only_loopback_may_be_bound() {
    let lan: SocketAddr = "192.168.1.20:7600".parse().expect("addr");
    let any: SocketAddr = "0.0.0.0:7600".parse().expect("addr");
    let local: SocketAddr = "127.0.0.1:7600".parse().expect("addr");
    let local6: SocketAddr = "[::1]:7600".parse().expect("addr");
    assert!(bind_allowed(&local, false).is_ok());
    assert!(bind_allowed(&local6, false).is_ok());
    assert!(bind_allowed(&lan, true).is_ok());
    for addr in [lan, any] {
        let why = bind_allowed(&addr, false).expect_err("refused");
        assert!(why.contains("token"), "{why}");
    }
}

#[test]
fn token_file_rules() {
    let dir = tmp("tokenfile");
    let file = dir.join("token");
    std::fs::write(&file, format!("  {TOKEN}  \nsecond line ignored\n")).expect("written");
    assert_eq!(load_token(&file).expect("loads"), TOKEN);
    std::fs::write(&file, "short\n").expect("written");
    assert!(load_token(&file).expect_err("refused").contains("shorter"));
    std::fs::write(&file, "").expect("written");
    assert!(
        load_token(&file).is_err(),
        "an empty file must not open the API"
    );
    assert!(
        load_token(&dir.join("missing"))
            .expect_err("refused")
            .contains("cannot read")
    );
}

#[test]
fn prepare_refuses_bad_configuration() {
    let dir = tmp("prepare");
    let file = dir.join("node.toml");
    let base = "[node]\nname = \"n\"\n[scan]\nroots = []\n";
    let check = |serve: &str| {
        std::fs::write(&file, format!("{base}{serve}")).expect("written");
        prepare(&file).map(|(_, state, addr)| (state.token.is_some(), addr))
    };
    let (has_token, addr) = check("").expect("defaults are fine");
    assert!(!has_token && addr.ip().is_loopback());
    assert!(
        check("[serve]\nbind = \"0.0.0.0:7600\"\n")
            .expect_err("refused")
            .contains("token")
    );
    assert!(
        check("[serve]\nbind = \"large12\"\n")
            .expect_err("refused")
            .contains("ip:port")
    );
    assert!(check("[serve]\ntoken_file = \"/nonexistent/t\"\n").is_err());
    assert!(prepare(&dir.join("missing.toml")).is_err());
}

#[tokio::test]
async fn serves_over_a_real_loopback_socket_after_a_background_scan() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let root = tmp("socket");
    std::fs::create_dir_all(root.join("proj/.git")).expect("fake checkout");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let addr = listener.local_addr().expect("addr");
    let server = tokio::spawn(serve_on(
        listener,
        config(&root),
        tools(),
        state(None),
        None,
    ));

    let mut answer = String::new();
    for _ in 0..100 {
        let mut stream = tokio::net::TcpStream::connect(addr)
            .await
            .expect("connects");
        let request = "GET /v1/projects HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n";
        stream.write_all(request.as_bytes()).await.expect("sends");
        answer.clear();
        stream.read_to_string(&mut answer).await.expect("reads");
        if answer.starts_with("HTTP/1.1 200") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    server.abort();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("\"project\":\"local/proj\""), "{answer}");
}

#[tokio::test]
async fn hub_mode_adds_the_fleet_api_behind_the_token_and_the_ui_without_it() {
    let nodes = vec![catalog_types::HubNode {
        name: "testnode".to_string(),
        url: "http://127.0.0.1:9".to_string(),
        token_file: None,
        ca_file: None,
    }];
    let hub = |token: Option<&'static str>| {
        let hub = hub_api::Hub {
            rules: Arc::new(node_status::rules::load(None).expect("defaults")),
            fleet: hub_store::Fleet::new("testnode", &nodes, vec![]),
            nodes: nodes.clone().into(),
            token_ok: Arc::new(move |given| token.is_none_or(|t| t == given)),
        };
        router_with_hub(state(token), Some(hub))
    };
    let ask = |router: axum::Router, path: &'static str, auth: Option<String>| async move {
        let mut request = Request::builder().uri(path);
        if let Some(value) = auth {
            request = request.header("authorization", value);
        }
        let response = router
            .oneshot(request.body(Body::empty()).expect("request"))
            .await
            .expect("answers");
        response.status()
    };
    let good = Some(format!("Bearer {TOKEN}"));
    assert_eq!(
        ask(hub(Some(TOKEN)), "/api/fleet", None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        ask(hub(Some(TOKEN)), "/api/fleet", good.clone()).await,
        StatusCode::OK
    );
    assert_eq!(
        ask(hub(Some(TOKEN)), "/v1/health", None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        ask(hub(Some(TOKEN)), "/", None).await,
        StatusCode::OK,
        "the page itself needs no token"
    );
    assert_eq!(
        ask(hub(Some(TOKEN)), "/assets/app.js", None).await,
        StatusCode::OK
    );
    assert_eq!(ask(hub(None), "/api/fleet", None).await, StatusCode::OK);

    // Without hub mode there is no fleet API and no UI.
    assert_eq!(
        ask(router(state(None)), "/api/fleet", None).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ask(router(state(None)), "/", None).await,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn terminal_routes_sit_behind_the_token_and_are_off_by_default() {
    // Declaring a session's agent is the one write a node takes.
    let ask = |method: &'static str,
               path: &'static str,
               token: Option<&'static str>,
               auth: Option<String>| async move {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        if let Some(value) = auth {
            request = request.header("authorization", value);
        }
        let response = router(state(token))
            .oneshot(request.body(Body::from("{}")).expect("request"))
            .await
            .expect("answers");
        response.status()
    };
    let declare = "/v1/sessions/work/agent";
    let good = || Some(format!("Bearer {TOKEN}"));
    for (method, path) in [
        ("POST", declare),
        ("GET", "/v1/sessions"),
        ("GET", "/v1/terminal"),
    ] {
        assert_eq!(
            ask(method, path, Some(TOKEN), None).await,
            StatusCode::UNAUTHORIZED,
            "{path}"
        );
    }
    assert_eq!(
        ask("POST", declare, Some(TOKEN), good()).await,
        StatusCode::FORBIDDEN,
        "disabled"
    );
    assert_eq!(
        ask("POST", declare, None, None).await,
        StatusCode::FORBIDDEN,
        "disabled"
    );
    assert_eq!(
        ask("GET", "/v1/terminal", Some(TOKEN), good()).await,
        StatusCode::FORBIDDEN,
        "disabled"
    );
    // The session list is read-only and always served.
    assert_eq!(
        ask("GET", "/v1/sessions", Some(TOKEN), good()).await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn serves_https_when_given_a_certificate_and_refuses_half_a_setup() {
    use node_api::serve::tls;
    let root = tmp("tls");
    fleet_tls::issue::ca(&root.join("ca")).expect("CA");
    let (cert, key) =
        fleet_tls::issue::cert(&root.join("ca"), "testnode", &[], &root).expect("cert");
    let addr: std::net::SocketAddr = "192.0.2.1:7600".parse().expect("addr");

    let mut with_tls = config(&root);
    assert!(tls(&with_tls, &addr).expect("no TLS configured").is_none());
    with_tls.serve.tls_cert = Some(cert.clone());
    assert!(
        tls(&with_tls, &addr).is_err(),
        "a certificate without a key is refused"
    );
    with_tls.serve.tls_key = Some(root.join("missing.key"));
    assert!(tls(&with_tls, &addr).is_err(), "a missing key is refused");
    with_tls.serve.tls_key = Some(key);
    let setup = tls(&with_tls, &addr).expect("loads").expect("configured");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let port = listener.local_addr().expect("addr").port();
    let server = tokio::spawn(serve_on(
        listener,
        with_tls,
        tools(),
        state(None),
        Some(setup),
    ));
    let ca_file = root.join("ca").join("fleet-ca.crt");
    let node = catalog_types::HubNode {
        name: "testnode".to_string(),
        url: format!("https://127.0.0.1:{port}"),
        token_file: None,
        ca_file: Some(ca_file),
    };
    let untrusted = catalog_types::HubNode {
        ca_file: None,
        ..node.clone()
    };
    let ask = |node: catalog_types::HubNode| {
        tokio::task::spawn_blocking(move || {
            hub_store::pull::fetch(&node, "/v1/health", std::time::Duration::from_secs(5))
        })
    };
    let body = ask(node).await.expect("joined").expect("answers over TLS");
    assert!(body.contains("testnode"), "{body}");
    assert!(
        ask(untrusted).await.expect("joined").is_err(),
        "the fleet CA must be named"
    );
    server.abort();
}

#[tokio::test]
async fn cleanup_runs_only_in_scanned_checkouts_and_deletes_only_when_allowed() {
    let ask = |state: AppState, route: &'static str, body: String| async move {
        let request = Request::builder()
            .method("POST")
            .uri(route)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("request");
        let response = router(state).oneshot(request).await.expect("answers");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        (
            status,
            serde_json::from_slice::<serde_json::Value>(&bytes).unwrap_or_default(),
        )
    };
    let scan = scanned("clean", None);
    let snapshot = node_api::state::current(&scan).expect("scanned");
    let repo = snapshot.report.placements[0].path.clone();
    let body = |path: &std::path::Path| {
        serde_json::json!({ "path": path, "level": "target", "confirm": path.file_name().map(|n| n.to_string_lossy()) }).to_string()
    };

    let (status, said) = ask(scan.clone(), "/v1/clean/plan", body(&repo)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["remote"], false);
    // Not a checkout of the scan: its parent directory.
    let parent = repo.parent().expect("parent").to_path_buf();
    assert_eq!(
        ask(scan.clone(), "/v1/clean/plan", body(&parent)).await.0,
        StatusCode::NOT_FOUND
    );
    // Deleting is off by default, and sits behind the token.
    assert_eq!(
        ask(scan.clone(), "/v1/clean", body(&repo)).await.0,
        StatusCode::FORBIDDEN
    );
    let guarded = scanned("clean-token", Some(TOKEN));
    assert_eq!(
        ask(guarded, "/v1/clean/plan", body(&repo)).await.0,
        StatusCode::UNAUTHORIZED
    );
    // Before the first scan there are no checkouts to clean.
    assert_eq!(
        ask(state(None), "/v1/clean/plan", body(&repo)).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn models_and_gpu_sit_behind_the_token_and_follow_the_models_configuration() {
    let dir = tmp("models");
    std::fs::write(dir.join("coder.gguf"), vec![b'x'; 1_500]).expect("model written");
    let file = dir.join("models.toml");
    let text = format!("[[roots]]\npath = {:?}\nkind = \"coding-llm\"\n", dir);
    std::fs::write(&file, text).expect("models configuration written");
    let with_models = |token| AppState {
        models: models_api::load(Some(&file)).expect("loads"),
        ..state(token)
    };
    let (status, _) = get(with_models(Some(TOKEN)), "/v1/models", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = get(with_models(Some(TOKEN)), "/v1/gpu", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let bearer = format!("Bearer {TOKEN}");
    let (status, body) = get(with_models(Some(TOKEN)), "/v1/models", Some(&bearer)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["configured"], true);
    assert_eq!(body["models"][0]["name"], "coder.gguf");
    assert_eq!(body["models"][0]["kind"], "coding-llm");
    assert_eq!(body["total_bytes"], 1_500);
    // No scan of the projects is needed, and a node without a
    // models configuration says so instead of failing.
    let (status, body) = get(state(None), "/v1/models", None).await;
    assert_eq!(
        (status, &body["configured"]),
        (StatusCode::OK, &serde_json::json!(false))
    );
    assert!(models_api::load(Some(&dir.join("absent.toml"))).is_err());
}

#[tokio::test]
async fn model_servers_are_listed_behind_the_token_and_changed_only_when_allowed() {
    let (status, _) = get(state(Some(TOKEN)), "/v1/servers", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = get(state(None), "/v1/servers", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["configured"], false);
    assert_eq!(body["servers"].as_array().map(Vec::len), Some(0));
    // A models configuration with [control] remote = true shows
    // up as a write route; without it the node stays read-only.
    let config = |remote| model_inventory::ModelsConfig {
        control: model_inventory::config::ControlSection { remote },
        ..Default::default()
    };
    let with = |remote| AppState {
        servers: model_serve::Servers::of(Some(&config(remote)), state(None).servers.tmux),
        ..state(None)
    };
    let (_, closed) = get(with(false), "/v1/", None).await;
    assert_eq!(closed["read_only"], true);
    let (_, open) = get(with(true), "/v1/", None).await;
    assert_eq!(open["read_only"], false);
    assert!(
        open["writes"][0]["route"]
            .as_str()
            .is_some_and(|r| r.contains("/v1/servers/{name}/start")),
        "{open}"
    );
}

#[tokio::test]
async fn launching_sits_behind_the_token_and_needs_terminals_enabled() {
    let (status, _) = get(state(Some(TOKEN)), "/v1/agents", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = get(state(None), "/v1/agents", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["enabled"], false, "terminals are off by default");
    assert_eq!(body["agents"].as_array().map(Vec::len), Some(0));
    let post = |state: AppState, auth: Option<&'static str>| async move {
        let mut request = Request::builder()
            .method("POST")
            .uri("/v1/sessions/launch")
            .header("content-type", "application/json");
        if let Some(value) = auth {
            request = request.header("authorization", value);
        }
        let body = Body::from(r#"{"path":"/src/app","agent":"claude"}"#);
        let response = router(state)
            .oneshot(request.body(body).expect("request"))
            .await
            .expect("router answers");
        response.status()
    };
    assert_eq!(
        post(state(Some(TOKEN)), None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(post(state(None), None).await, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn status_is_judged_from_the_scan_and_waits_for_it() {
    let (code, body) = get(state(None), "/v1/status", None).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (code, body) = get(scanned("status", None), "/v1/status", None).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    assert_eq!(body["node"], "testnode");
    let indicators = body["indicators"].as_array().expect("indicators");
    // No wear store is configured: said in gray, not left out.
    let wear = indicators
        .iter()
        .find(|i| i["id"] == "snapshot-age")
        .expect("wear line");
    assert_eq!(wear["level"], "gray");
    let counted = ["red", "yellow", "green", "gray"].map(|l| body[l].as_u64().unwrap_or(0));
    assert_eq!(counted.iter().sum::<u64>() as usize, indicators.len());
    let (code, _) = get(scanned("status-token", Some(TOKEN)), "/v1/status", None).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
}

/// The quick pass reads git state and lists every checkout, but
/// measures nothing: the rows say so.
#[test]
fn a_quick_gather_lists_checkouts_without_sizes() {
    let root = tmp("quick");
    std::fs::create_dir_all(root.join("proj/.git")).expect("fake checkout");
    let quick = gather(&config(&root), &tools(), false);
    assert_eq!(quick.report.placements.len(), 1);
    let row = &quick.report.placements[0];
    assert!(row.measuring);
    assert!(row.usage.is_none());
    let full = gather(&config(&root), &tools(), true);
    assert!(!full.report.placements[0].measuring);
}

/// A scan kept on disk is served at the next start, its sizes
/// marked as not fresh; a missing or unreadable file gives nothing.
#[test]
fn a_kept_scan_is_restored_with_its_sizes_marked_old() {
    let root = tmp("kept");
    std::fs::create_dir_all(root.join("proj/.git")).expect("fake checkout");
    let full = gather(&config(&root), &tools(), true);
    let file = root.join("last-scan.toml");
    std::fs::write(&file, toml::to_string(&full).expect("serializes")).expect("written");
    let back: Snapshot = restore(&file).expect("restored");
    assert_eq!(back.report.placements.len(), 1);
    assert!(back.report.placements[0].measuring);
    assert_eq!(
        back.report.placements[0].usage,
        full.report.placements[0].usage
    );
    assert_eq!(back.report.generated_at, full.report.generated_at);
    assert!(restore(&root.join("absent.toml")).is_none());
    std::fs::write(root.join("bad.toml"), "not = [toml").expect("written");
    assert!(restore(&root.join("bad.toml")).is_none());
}
