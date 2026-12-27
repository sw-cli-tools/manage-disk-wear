//! Terminals end to end: a real PTY behind a real WebSocket on a
//! loopback port. tmux tests use a private tmux socket and skip
//! when tmux is not installed. `fixtures-list-panes.txt` is
//! hand-written in the format tmux 3.4 printed here, not a capture.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue};
use catalog_types::SessionList;
use futures_util::{SinkExt, StreamExt};
use pty_serve::command::{Settings, plan, session_name, tmux_available};
use pty_serve::socket::resize_request;
use pty_serve::{Terminal, router, same_origin};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

type Client =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn settings(socket: Option<&str>, tmux: &str) -> Settings {
    Settings {
        enabled: true,
        tmux: PathBuf::from(tmux),
        tmux_socket: socket.map(String::from),
        shell: PathBuf::from("/bin/sh"),
    }
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pty-serve-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

/// Serve the terminal routes on a loopback port; `checkout` is
/// the only checkout the node knows. Returns `host:port`.
async fn serve(settings: Settings, checkout: PathBuf) -> String {
    let known = checkout.clone();
    let terminal = Terminal {
        settings: Arc::new(settings),
        checkout: Arc::new(move |path| (path == known.to_string_lossy()).then(|| known.clone())),
        home: checkout,
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let addr = listener.local_addr().expect("addr").to_string();
    tokio::spawn(async move { axum::serve(listener, router(terminal)).await });
    addr
}

/// Read frames until the collected output contains `needle`;
/// returns everything read. Panics after ten seconds.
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

async fn type_line(client: &mut Client, line: &str) {
    let bytes = format!("{line}\n").into_bytes();
    client
        .send(Message::Binary(bytes.into()))
        .await
        .expect("sent");
}

/// The HTTP status a WebSocket upgrade is refused with.
async fn refused(url: &str, origin: Option<&str>) -> u16 {
    let mut request = url.into_client_request().expect("request");
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("origin", HeaderValue::from_str(origin).expect("header"));
    }
    match tokio_tungstenite::connect_async(request).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => response.status().as_u16(),
        other => panic!(
            "expected an HTTP refusal, got {:?}",
            other.map(|_| "a connection")
        ),
    }
}

#[test]
fn session_names_are_safe_for_tmux() {
    assert_eq!(session_name("agentrail-rs"), "agentrail-rs");
    assert_eq!(session_name("my.proj:1 x"), "my_proj_1_x");
    assert_eq!(session_name(""), "console");
    assert_eq!(session_name(&"a".repeat(200)).len(), 64);
}

#[test]
fn with_tmux_a_terminal_attaches_or_creates_a_named_session() {
    let cwd = PathBuf::from("/src/my.repo");
    let launch = plan(&settings(None, "tmux"), true, None, &cwd).expect("plan");
    assert_eq!(launch.program, PathBuf::from("tmux"));
    assert_eq!(
        launch.args,
        ["new-session", "-A", "-s", "my_repo", "-c", "/src/my.repo"]
    );
    assert_eq!(launch.session.as_deref(), Some("my_repo"));
    assert!(launch.persistent);

    let launch = plan(
        &settings(Some("fleet"), "tmux"),
        true,
        Some("agent 1"),
        &cwd,
    )
    .expect("plan");
    assert_eq!(launch.args[..5], ["-L", "fleet", "new-session", "-A", "-s"]);
    assert_eq!(launch.session.as_deref(), Some("agent_1"));
}

#[test]
fn without_tmux_a_shell_is_flagged_not_persistent_and_sessions_are_refused() {
    let cwd = PathBuf::from("/src/repo");
    let launch = plan(&settings(None, "tmux"), false, None, &cwd).expect("plan");
    assert_eq!(launch.program, PathBuf::from("/bin/sh"));
    assert_eq!((launch.session, launch.persistent), (None, false));
    assert_eq!(launch.cwd, cwd);
    let why = plan(&settings(None, "tmux"), false, Some("main"), &cwd).expect_err("no tmux");
    assert!(why.contains("tmux") && why.contains("main"), "{why}");
    assert!(!tmux_available(&settings(None, "/nonexistent/tmux")));
}

#[test]
fn origin_must_match_host_when_a_browser_sends_one() {
    let headers = |pairs: &[(&'static str, &'static str)]| {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(*name, HeaderValue::from_static(value));
        }
        map
    };
    assert!(
        same_origin(&headers(&[("host", "large12:7600")])),
        "programs send no origin"
    );
    assert!(same_origin(&headers(&[
        ("host", "large12:7600"),
        ("origin", "http://large12:7600")
    ])));
    assert!(same_origin(&headers(&[
        ("host", "Large12:7600"),
        ("origin", "http://large12:7600")
    ])));
    for origin in [
        "http://evil.example",
        "http://large12:7601",
        "null",
        "large12:7600",
    ] {
        assert!(
            !same_origin(&headers(&[("host", "large12:7600"), ("origin", origin)])),
            "{origin}"
        );
    }
    assert!(
        !same_origin(&headers(&[("origin", "http://large12:7600")])),
        "no host"
    );
}

#[test]
fn resize_messages_are_parsed_and_anything_else_is_ignored() {
    assert_eq!(
        resize_request(r#"{"type":"resize","cols":120,"rows":40}"#),
        Some((120, 40))
    );
    for text in [
        "",
        "resize",
        r#"{"type":"resize","cols":-1,"rows":4}"#,
        r#"{"type":"resize","cols":99999,"rows":4}"#,
        r#"{"type":"input","cols":1,"rows":1}"#,
        r#"{"cols":1,"rows":1}"#,
    ] {
        assert_eq!(resize_request(text), None, "{text}");
    }
}

#[tokio::test]
async fn a_shell_runs_behind_the_socket_and_follows_resize() {
    let dir = tmp("shell");
    let addr = serve(settings(None, "/nonexistent/tmux"), dir.clone()).await;
    let url = format!(
        "ws://{addr}/v1/terminal?path={}&cols=80&rows=24",
        dir.display()
    );
    let (mut client, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("connects");

    let hello = read_until(&mut client, "hello").await;
    assert!(hello.contains(r#""persistent":false"#), "{hello}");
    assert!(hello.contains(r#""session":null"#), "{hello}");

    type_line(&mut client, "echo fleet-$((40+2))").await;
    read_until(&mut client, "fleet-42").await;
    // The shell starts in the checkout: its name, upper-cased so
    // the echo of the typed line cannot satisfy the wait.
    type_line(&mut client, r#"basename "$(pwd)" | tr a-z A-Z"#).await;
    let name = dir
        .file_name()
        .expect("name")
        .to_string_lossy()
        .to_uppercase();
    read_until(&mut client, &name).await;

    client
        .send(Message::Text(
            r#"{"type":"resize","cols":100,"rows":30}"#.into(),
        ))
        .await
        .expect("sent");
    type_line(&mut client, "stty size").await;
    read_until(&mut client, "30 100").await;

    type_line(&mut client, "exit").await;
    read_until(&mut client, r#"{"type":"exit"}"#).await;
}

#[tokio::test]
async fn terminals_are_refused_when_disabled_cross_origin_or_outside_a_checkout() {
    let dir = tmp("refuse");
    let mut off = settings(None, "/nonexistent/tmux");
    off.enabled = false;
    let disabled = serve(off, dir.clone()).await;
    assert_eq!(
        refused(&format!("ws://{disabled}/v1/terminal"), None).await,
        403
    );

    let addr = serve(settings(None, "/nonexistent/tmux"), dir.clone()).await;
    let url = format!("ws://{addr}/v1/terminal");
    assert_eq!(refused(&url, Some("http://evil.example")).await, 403);
    // A node without terminals still lists its sessions (read-only)
    // and says that it serves no terminals; declaring is refused.
    let list: SessionList =
        serde_json::from_str(&http_get(&disabled, "/v1/sessions").await).expect("SessionList");
    assert!(!list.terminals);
    let answer = http(&disabled, "POST", "/v1/sessions/x/agent", "{}").await;
    assert!(answer.contains("enabled = true"), "{answer}");
    assert_eq!(refused(&format!("{url}?path=/etc"), None).await, 404);
    assert_eq!(
        refused(&format!("{url}?path={}/..", dir.display()), None).await,
        404
    );
    // Without tmux a named session cannot be attached: told over the socket.
    let (mut client, _) = tokio_tungstenite::connect_async(format!("{url}?session=main"))
        .await
        .expect("connects");
    let said = read_until(&mut client, "error").await;
    assert!(said.contains("tmux"), "{said}");
    // The page's own origin is accepted.
    let mut request = url.as_str().into_client_request().expect("request");
    request.headers_mut().insert(
        "origin",
        HeaderValue::from_str(&format!("http://{addr}")).expect("header"),
    );
    let (mut client, _) = tokio_tungstenite::connect_async(request)
        .await
        .expect("same origin connects");
    read_until(&mut client, "hello").await;
}

#[tokio::test]
async fn a_tmux_session_outlives_the_socket_and_is_listed() {
    let socket = format!("pty-serve-test-{}", std::process::id());
    let tmux = settings(Some(&socket), "tmux");
    if !tmux_available(&tmux) {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let dir = tmp("tmux");
    let addr = serve(tmux, dir.clone()).await;
    let url = format!(
        "ws://{addr}/v1/terminal?session=keep&path={}",
        dir.display()
    );

    let (mut client, _) = tokio_tungstenite::connect_async(url.as_str())
        .await
        .expect("connects");
    let hello = read_until(&mut client, "hello").await;
    assert!(
        hello.contains(r#""persistent":true"#) && hello.contains(r#""session":"keep""#),
        "{hello}"
    );
    type_line(&mut client, "echo persist-$((20+3))").await;
    read_until(&mut client, "persist-23").await;
    drop(client);

    // The socket is gone; the session is still there, detached.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let body = http_get(&addr, "/v1/sessions").await;
    let list: SessionList = serde_json::from_str(&body).expect("SessionList");
    assert!(list.tmux);
    let keep = list
        .sessions
        .iter()
        .find(|s| s.name == "keep")
        .expect("session listed");
    assert_eq!(keep.attached, 0, "{keep:?}");
    assert_eq!(
        keep.cwd
            .as_deref()
            .map(std::path::Path::new)
            .and_then(|p| p.file_name()),
        dir.file_name()
    );

    assert!(list.terminals);
    assert_eq!(keep.agent, None, "nothing declared, nothing detected");

    // Declare what the session runs; the list then says so (CAT-7).
    let declared = r#"{"cli":"claude","model":"fable-5","runs_on":"cloud"}"#;
    let answer = http(&addr, "POST", "/v1/sessions/keep/agent", declared).await;
    assert!(answer.contains(r#""ok":true"#), "{answer}");
    let list: SessionList =
        serde_json::from_str(&http_get(&addr, "/v1/sessions").await).expect("SessionList");
    let agent = list
        .sessions
        .iter()
        .find(|s| s.name == "keep")
        .and_then(|s| s.agent.clone())
        .expect("agent");
    assert_eq!(
        (agent.cli.as_deref(), agent.model.as_deref(), agent.declared),
        (Some("claude"), Some("fable-5"), true)
    );
    assert_eq!(
        (agent.runs_on.as_deref(), agent.provider),
        (Some("cloud"), None)
    );
    for (path, body, why) in [
        ("/v1/sessions/nosuch/agent", declared, "no tmux session"),
        (
            "/v1/sessions/keep/agent",
            r#"{"modle":"x"}"#,
            "unknown field",
        ),
        (
            "/v1/sessions/keep/agent",
            "{\"model\":\"a\\nb\"}",
            "one line",
        ),
    ] {
        let answer = http(&addr, "POST", path, body).await;
        assert!(
            answer.contains("error") && answer.contains(why),
            "{path} {body}: {answer}"
        );
    }

    // Attaching again shows what was typed before.
    let (mut client, _) = tokio_tungstenite::connect_async(url.as_str())
        .await
        .expect("reconnects");
    read_until(&mut client, "persist-23").await;
    drop(client);

    let _ = std::process::Command::new("tmux")
        .args(["-L", &socket, "kill-server"])
        .status();
}

/// A plain HTTP GET over a raw socket; returns the body.
async fn http_get(addr: &str, path: &str) -> String {
    http(addr, "GET", path, "").await
}

/// A plain HTTP request with a JSON body over a raw socket;
/// returns the answer's body.
async fn http(addr: &str, method: &str, path: &str, body: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(addr)
        .await
        .expect("connects");
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.expect("written");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.expect("read");
    answer
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or_default()
}
