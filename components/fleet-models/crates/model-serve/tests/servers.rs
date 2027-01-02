//! Model servers against a real tmux on a private socket (those
//! tests are skipped where tmux is absent), with `sleep` and
//! `false` standing in for a model server.

use std::path::PathBuf;
use std::process::Command;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use model_inventory::ModelsConfig;
use model_inventory::config::{ControlSection, Server};
use model_serve::status::{state, unusable};
use model_serve::tmux::Pane;
use model_serve::{Servers, State, Tmux, command, list};
use tower::ServiceExt;

fn definition(name: &str, program: &str, args: &[&str]) -> Server {
    Server {
        name: name.to_string(),
        program: PathBuf::from(program),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: None,
        env: Default::default(),
        model: Some(PathBuf::from("/models/qwen4.gguf")),
        port: None,
        health_url: None,
        expected_memory_mib: Some(2048),
        start_secs: 120,
    }
}

/// Servers on a private tmux socket, or `None` without tmux.
fn servers(socket: &str, definitions: Vec<Server>, remote: bool) -> Option<Servers> {
    let has_tmux = Command::new("tmux")
        .arg("-V")
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_tmux {
        eprintln!("skipped: no tmux");
        return None;
    }
    let config = ModelsConfig {
        servers: definitions,
        control: ControlSection { remote },
        ..Default::default()
    };
    let tmux = Tmux {
        program: "tmux".into(),
        socket: Some(format!("model-serve-{socket}-{}", std::process::id())),
    };
    Some(Servers::of(Some(&config), tmux))
}

/// Ends the private tmux server when the test ends.
struct Cleanup(Tmux);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let socket = self.0.socket.clone().unwrap_or_default();
        let _ = Command::new("tmux")
            .args(["-L", &socket, "kill-server"])
            .output();
    }
}

fn pane(exited: Option<i32>) -> Pane {
    Pane {
        session: "model-x".into(),
        exited,
        pid: Some(7),
        created: Some(1),
    }
}

#[test]
fn a_state_is_decided_from_what_was_seen() {
    assert_eq!(state(None, None, None, 120), (State::Stopped, None));
    let (ended, why) = state(Some(&pane(Some(3))), Some(Ok(())), Some(5), 120);
    assert_eq!(ended, State::Failing);
    assert!(why.is_some_and(|w| w.contains("status 3")));
    assert_eq!(
        state(Some(&pane(None)), Some(Ok(())), Some(5), 120).0,
        State::Healthy
    );
    let refused = || Some(Err("connection refused".to_string()));
    assert_eq!(
        state(Some(&pane(None)), refused(), Some(119), 120),
        (State::Starting, Some("connection refused".into()))
    );
    assert_eq!(
        state(Some(&pane(None)), refused(), Some(120), 120).0,
        State::Failing
    );
    assert_eq!(
        state(Some(&pane(None)), refused(), None, 120).0,
        State::Starting
    );
    let (unchecked, why) = state(Some(&pane(None)), None, Some(5), 120);
    assert_eq!(
        unchecked,
        State::Running,
        "not called healthy without a check"
    );
    assert!(why.is_some_and(|w| w.contains("health_url")));
}

#[test]
fn names_must_be_plain_and_unique() {
    let all = [
        definition("qwen4", "sleep", &[]),
        definition("a b", "sleep", &[]),
        definition("", "sleep", &[]),
        definition("x.y", "sleep", &[]),
        definition("qwen4", "sleep", &[]),
        definition("dora2_mlx-4", "sleep", &[]),
    ];
    let bad: Vec<bool> = (0..all.len())
        .map(|i| unusable(&all, i).is_some())
        .collect();
    assert_eq!(bad, [false, true, true, true, true, false]);
    assert!(unusable(&all, 4).is_some_and(|w| w.contains("twice")));
}

#[test]
fn a_node_without_servers_reports_none_and_asks_nothing() {
    let tmux = Tmux {
        program: "/nonexistent/tmux".into(),
        socket: None,
    };
    let none = list(&Servers::of(None, tmux.clone()));
    assert!(!none.configured && none.servers.is_empty() && none.problems.is_empty());
    assert!(command::table(&none).contains("no model servers"));
    // With definitions and no tmux, they are listed as stopped
    // and the reason tmux failed is a problem.
    let config = ModelsConfig {
        servers: vec![definition("qwen4", "sleep", &["1"])],
        ..Default::default()
    };
    let listed = list(&Servers::of(Some(&config), tmux.clone()));
    assert_eq!(listed.servers[0].state, State::Stopped);
    assert!(
        listed.problems[0].contains("/nonexistent/tmux"),
        "{:?}",
        listed.problems
    );
    let refused = command::act(&Servers::of(Some(&config), tmux), "qwen4", true);
    assert_eq!(refused.map_err(|e| e.0), Err(500));
}

#[test]
fn a_server_is_started_watched_and_stopped_in_its_own_tmux_session() {
    let mut checked = definition("checked", "sleep", &["300"]);
    // A port nothing listens on: the check fails, so it is
    // "starting" within its start time.
    checked.port = Some(1);
    let mut late = definition("late", "sleep", &["300"]);
    late.port = Some(1);
    late.start_secs = 0;
    let definitions = vec![
        definition("plain", "sleep", &["300"]),
        definition("broken", "false", &[]),
        checked,
        late,
    ];
    let Some(servers) = servers("life", definitions, false) else {
        return;
    };
    let _cleanup = Cleanup(servers.tmux.clone());

    let before = list(&servers);
    assert!(
        before
            .servers
            .iter()
            .all(|s| s.state == State::Stopped && s.pid.is_none()),
        "{before:?}"
    );
    assert_eq!(
        command::act(&servers, "plain", false).map_err(|e| e.0),
        Err(409),
        "not running"
    );
    assert_eq!(
        command::act(&servers, "nope", true).map_err(|e| e.0),
        Err(404)
    );

    for name in ["plain", "broken", "checked", "late"] {
        assert_eq!(command::act(&servers, name, true), Ok(()), "{name}");
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    let running = list(&servers);
    let of = |name: &str| {
        running
            .servers
            .iter()
            .find(|s| s.name == name)
            .expect("listed")
            .clone()
    };
    let plain = of("plain");
    assert_eq!(
        (plain.state, plain.session.as_str()),
        (State::Running, "model-plain")
    );
    assert!(
        plain.pid.is_some() && plain.uptime_seconds.is_some_and(|up| up < 60),
        "{plain:?}"
    );
    assert!(plain.memory_bytes.is_some_and(|b| b > 0), "{plain:?}");
    assert_eq!(plain.expected_memory_bytes, Some(2048 * 1024 * 1024));
    assert_eq!(plain.gpu_memory_bytes, None, "not guessed");
    let broken = of("broken");
    assert_eq!((broken.state, broken.pid), (State::Failing, None));
    assert!(broken.detail.is_some_and(|d| d.contains("status 1")));
    assert_eq!(of("checked").state, State::Starting);
    assert_eq!(of("late").state, State::Failing);
    assert!(of("late").detail.is_some_and(|d| d.contains("port 1")));

    // The program is what was configured, run without a shell.
    let socket = servers.tmux.socket.clone().expect("socket");
    let seen = Command::new("tmux")
        .args([
            "-L",
            &socket,
            "list-panes",
            "-t",
            "=model-plain:",
            "-F",
            "#{pane_start_command}",
        ])
        .output()
        .expect("tmux");
    assert!(
        String::from_utf8_lossy(&seen.stdout).contains("sleep 300"),
        "{seen:?}"
    );

    assert_eq!(
        command::act(&servers, "plain", true).map_err(|e| e.0),
        Err(409),
        "already running"
    );
    // A server whose program ended can be started again.
    assert_eq!(command::act(&servers, "broken", true), Ok(()));
    for name in ["plain", "broken", "checked", "late"] {
        assert_eq!(command::act(&servers, name, false), Ok(()), "{name}");
    }
    assert!(
        list(&servers)
            .servers
            .iter()
            .all(|s| s.state == State::Stopped)
    );
    let table = command::table(&running);
    assert!(
        table.contains("plain") && table.contains("failing") && table.contains("status 1"),
        "{table}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_health_url_decides_healthy_and_the_environment_and_directory_are_passed() {
    // The test itself answers the health check.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let app = axum::Router::new()
        .route("/health", axum::routing::get(|| async { "ok" }))
        .route(
            "/sick",
            axum::routing::get(|| async { StatusCode::SERVICE_UNAVAILABLE }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await });

    let dir = std::env::temp_dir().join(format!("model-serve-cwd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut well = definition("well", "sleep", &["300"]);
    well.health_url = Some(format!("http://127.0.0.1:{port}/health"));
    well.cwd = Some(dir.clone());
    well.env.insert("MODEL_FLAG".into(), "a b".into());
    let mut sick = definition("sick", "sleep", &["300"]);
    sick.health_url = Some(format!("http://127.0.0.1:{port}/sick"));
    let mut open = definition("open", "sleep", &["300"]);
    open.port = Some(port);
    let Some(servers) = servers("health", vec![well, sick, open], false) else {
        return;
    };
    let _cleanup = Cleanup(servers.tmux.clone());
    for name in ["well", "sick", "open"] {
        assert_eq!(command::act(&servers, name, true), Ok(()));
    }
    let watched = servers.clone();
    let listed = tokio::task::spawn_blocking(move || list(&watched))
        .await
        .expect("listed");
    let states: Vec<_> = listed.servers.iter().map(|s| s.state).collect();
    assert_eq!(
        states,
        [State::Healthy, State::Starting, State::Healthy],
        "{listed:?}"
    );
    assert!(
        listed.servers[1]
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("HTTP 503"))
    );

    let socket = servers.tmux.socket.clone().expect("socket");
    let show = |what: &[&str]| {
        let out = Command::new("tmux")
            .args(["-L", &socket])
            .args(what)
            .output()
            .expect("tmux");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert!(
        show(&["show-environment", "-t", "=model-well", "MODEL_FLAG"]).contains("MODEL_FLAG=a b")
    );
    let cwd = show(&[
        "list-panes",
        "-t",
        "=model-well:",
        "-F",
        "#{pane_current_path}",
    ]);
    assert!(
        cwd.trim()
            .ends_with(dir.file_name().and_then(|n| n.to_str()).expect("name")),
        "{cwd}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_routes_list_always_and_change_only_when_allowed() {
    let ask = |servers: Servers, method: &'static str, path: &'static str| async move {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("request");
        let response = model_serve::http::router(servers)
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
        (
            status,
            serde_json::from_slice::<serde_json::Value>(&bytes).unwrap_or_default(),
        )
    };
    let Some(closed) = servers(
        "routes-off",
        vec![definition("qwen4", "sleep", &["300"])],
        false,
    ) else {
        return;
    };
    let _cleanup = Cleanup(closed.tmux.clone());
    let (status, body) = ask(closed.clone(), "GET", "/v1/servers").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (&body["remote"], &body["servers"][0]["state"]),
        (&serde_json::json!(false), &serde_json::json!("stopped"))
    );
    let (status, body) = ask(closed.clone(), "POST", "/v1/servers/qwen4/start").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|e| e.contains("[control] remote"))
    );
    assert_eq!(
        list(&closed).servers[0].state,
        State::Stopped,
        "nothing was started"
    );

    let Some(open) = servers(
        "routes-on",
        vec![definition("qwen4", "sleep", &["300"])],
        true,
    ) else {
        return;
    };
    let _cleanup2 = Cleanup(open.tmux.clone());
    let (status, body) = ask(open.clone(), "POST", "/v1/servers/qwen4/start").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["servers"][0]["state"], "running");
    assert_eq!(
        ask(open.clone(), "POST", "/v1/servers/qwen4/start").await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        ask(open.clone(), "POST", "/v1/servers/nope/start").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ask(open.clone(), "POST", "/v1/servers/qwen4/restart")
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ask(open.clone(), "GET", "/v1/servers/qwen4/start").await.0,
        StatusCode::METHOD_NOT_ALLOWED
    );
    let (status, body) = ask(open.clone(), "POST", "/v1/servers/qwen4/stop").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["servers"][0]["state"], "stopped");
    assert_eq!(
        ask(open, "POST", "/v1/servers/qwen4/stop").await.0,
        StatusCode::CONFLICT
    );
}

#[test]
fn a_start_that_leaves_no_session_is_an_error() {
    // ISSUE-13: with a socket given as a path, tmux exits 0 and
    // starts nothing.
    let socket = format!("/nonexistent-dir-{}/tmux.sock", std::process::id());
    let Some(servers) = servers(&socket, vec![definition("ghost", "sleep", &["300"])], false)
    else {
        return;
    };
    let started = model_serve::tmux::start(&servers.tmux, &servers.definitions[0]);
    let why = started.expect_err("nothing runs, so it must not say started");
    assert!(why.contains("model-ghost"), "{why}");
}
