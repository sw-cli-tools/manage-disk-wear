//! Launching agent sessions: the plan from configuration alone,
//! and real sessions on a private tmux socket (skipped where
//! tmux is absent), with `sleep` standing in for an agent CLI.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use model_inventory::config::{Agent, Endpoint};
use model_serve::Tmux;
use model_serve::launch::{Ask, Launcher, plan, router, start};
use tower::ServiceExt;

fn agent(name: &str, program: &str, args: &[&str]) -> Agent {
    Agent {
        name: name.to_string(),
        program: PathBuf::from(program),
        args: args.iter().map(|a| a.to_string()).collect(),
        env: Default::default(),
    }
}

fn endpoint(name: &str, model: Option<&str>, url: Option<&str>, agents: &[&str]) -> Endpoint {
    Endpoint {
        name: name.to_string(),
        model: model.map(String::from),
        provider: Some("llama.cpp".to_string()),
        runs_on: Some("beast48".to_string()),
        url: url.map(String::from),
        agents: agents.iter().map(|a| a.to_string()).collect(),
        env: [("OPENAI_BASE_URL".to_string(), "{url}".to_string())].into(),
    }
}

/// A launcher whose only checkout is `checkout`.
fn launcher(socket: &str, checkout: PathBuf, enabled: bool) -> Launcher {
    let mut opencode = agent("opencode", "sleep", &["300"]);
    opencode.env.insert("AGENT_MODEL".into(), "{model}".into());
    Launcher {
        enabled,
        agents: vec![
            agent("claude", "sleep", &["301"]),
            agent("codex", "sleep", &["302", "--model", "{model}"]),
            opencode,
            agent("missing", "/nonexistent/agent-cli", &[]),
            agent("bad name", "sleep", &["1"]),
        ]
        .into(),
        endpoints: vec![
            endpoint(
                "qwen4",
                None,
                Some("http://beast48:8081/v1"),
                &["opencode", "codex"],
            ),
            endpoint("fable", Some("claude-fable"), None, &[]),
        ]
        .into(),
        tmux: Tmux {
            program: "tmux".into(),
            socket: Some(format!("model-serve-{socket}-{}", std::process::id())),
        },
        checkout: Arc::new(move |path| {
            (std::path::Path::new(path) == checkout).then(|| checkout.clone())
        }),
    }
}

fn ask(path: &str, agent: &str, endpoint: Option<&str>) -> Ask {
    Ask {
        path: path.to_string(),
        agent: agent.to_string(),
        endpoint: endpoint.map(String::from),
    }
}

fn has_tmux() -> bool {
    let found = Command::new("tmux")
        .arg("-V")
        .output()
        .is_ok_and(|o| o.status.success());
    if !found {
        eprintln!("skipped: no tmux");
    }
    found
}

struct Cleanup(Tmux);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let socket = self.0.socket.clone().unwrap_or_default();
        let _ = Command::new("tmux")
            .args(["-L", &socket, "kill-server"])
            .output();
    }
}

#[test]
fn a_plan_fills_in_the_model_and_names_the_session() {
    let launcher = launcher("plan", PathBuf::from("/src/my.app"), true);
    let made = plan(&launcher, &ask("/src/my.app", "codex", Some("qwen4"))).expect("plans");
    assert_eq!(made.session, "my_app-codex");
    assert_eq!(made.cwd, PathBuf::from("/src/my.app"));
    assert_eq!(made.command, ["sleep", "302", "--model", "qwen4"]);
    assert_eq!(made.env, ["OPENAI_BASE_URL=http://beast48:8081/v1"]);
    let declared = made.declared.clone().map(Option::unwrap_or_default);
    assert_eq!(declared, ["codex", "qwen4", "llama.cpp", "beast48"]);
    assert!(
        !serde_json::to_string(&made)
            .expect("json")
            .contains("OPENAI_BASE_URL"),
        "env is not served"
    );

    // An endpoint's model defaults to its name, and can differ.
    let named = plan(&launcher, &ask("/src/my.app", "claude", Some("fable")));
    // fable has no url, and its env asks for one.
    assert_eq!(named.map_err(|e| e.0), Err(400));
    // No endpoint: nothing about the model is declared.
    let bare = plan(&launcher, &ask("/src/my.app", "claude", None)).expect("plans");
    assert_eq!(
        bare.declared,
        [Some("claude".to_string()), None, None, None]
    );
    assert_eq!(
        (bare.command.as_slice(), bare.env.len()),
        (["sleep".to_string(), "301".to_string()].as_slice(), 0)
    );
}

#[test]
fn a_plan_refuses_what_cannot_work() {
    let launcher = launcher("refuse", PathBuf::from("/src/app"), true);
    let status = |a: Ask| plan(&launcher, &a).map_err(|e| e.0).err();
    assert_eq!(
        status(ask("/src/other", "claude", None)),
        Some(404),
        "not a checkout"
    );
    assert_eq!(status(ask("/src/app", "nope", None)), Some(404));
    assert_eq!(status(ask("/src/app", "bad name", None)), Some(404));
    assert_eq!(status(ask("/src/app", "claude", Some("nope"))), Some(404));
    assert_eq!(
        status(ask("/src/app", "claude", Some("qwen4"))),
        Some(400),
        "qwen4 is not for claude"
    );
    assert_eq!(
        status(ask("/src/app", "codex", None)),
        Some(400),
        "codex needs a model"
    );
    let why = plan(&launcher, &ask("/src/app", "codex", None))
        .expect_err("refused")
        .1;
    assert!(why.contains("codex needs a model"), "{why}");
}

#[test]
fn an_agent_starts_in_the_checkout_with_its_declaration() {
    if !has_tmux() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("model-serve-launch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("checkout dir");
    let path = dir.to_string_lossy().into_owned();
    let launcher = launcher("launch", dir.clone(), true);
    let _cleanup = Cleanup(launcher.tmux.clone());
    let made = plan(&launcher, &ask(&path, "opencode", Some("qwen4"))).expect("plans");
    assert_eq!(start(&launcher.tmux, &made), Ok(()));

    let socket = launcher.tmux.socket.clone().expect("socket");
    let show = |what: &[&str]| {
        let out = Command::new("tmux")
            .args(["-L", &socket])
            .args(what)
            .output()
            .expect("tmux");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let target = format!("={}:", made.session);
    let format = "#{pane_current_path}|#{pane_start_command}|#{@fleet_cli}|#{@fleet_model}|#{@fleet_provider}|#{@fleet_runs_on}|#{remain-on-exit}";
    let seen = show(&["list-panes", "-t", &target, "-F", format]);
    let fields: Vec<&str> = seen.split('|').collect();
    assert!(
        fields[0].ends_with(dir.file_name().and_then(|n| n.to_str()).expect("name")),
        "{seen}"
    );
    assert_eq!(
        fields[1..6],
        ["sleep 300", "opencode", "qwen4", "llama.cpp", "beast48"],
        "{seen}"
    );
    let env = show(&["show-environment", "-t", &format!("={}", made.session)]);
    assert!(
        env.contains("AGENT_MODEL=qwen4") && env.contains("OPENAI_BASE_URL=http://beast48:8081/v1"),
        "{env}"
    );
    assert_eq!(
        show(&["show-options", "-t", &target, "-v", "remain-on-exit"]),
        "off",
        "the session ends with the agent"
    );

    // The same checkout and agent again is refused, not doubled.
    assert_eq!(start(&launcher.tmux, &made).map_err(|e| e.0), Err(409));
    // An agent that is not installed leaves no session behind.
    let gone = plan(&launcher, &ask(&path, "missing", None)).expect("plans");
    let failed = start(&launcher.tmux, &gone).expect_err("fails");
    assert_eq!(failed.0, 500);
    assert!(
        failed.1.contains("ended at once") && failed.1.contains("/nonexistent/agent-cli"),
        "{}",
        failed.1
    );
    assert!(!show(&["list-sessions", "-F", "#{session_name}"]).contains(&gone.session));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_routes_list_choices_and_launch_only_when_terminals_are_enabled() {
    let send = |launcher: Launcher, method: &'static str, path: &'static str, body: String| async move {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("request");
        let response = router(launcher).oneshot(request).await.expect("answers");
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
    let dir = std::env::temp_dir().join(format!("model-serve-routes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("checkout dir");
    let body = |agent: &str| serde_json::json!({ "path": dir, "agent": agent }).to_string();

    let closed = launcher("launch-off", dir.clone(), false);
    let (status, said) = send(closed.clone(), "GET", "/v1/agents", String::new()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(said["enabled"], false);
    assert_eq!(said["agents"][1]["name"], "codex");
    assert_eq!(
        (
            &said["agents"][1]["needs_model"],
            &said["agents"][0]["needs_model"]
        ),
        (&serde_json::json!(true), &serde_json::json!(false))
    );
    assert_eq!(said["endpoints"][0]["model"], "qwen4");
    assert!(
        !said.to_string().contains("OPENAI_BASE_URL"),
        "environment is not served"
    );
    let (status, said) = send(closed, "POST", "/v1/sessions/launch", body("claude")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(
        said["error"]
            .as_str()
            .is_some_and(|e| e.contains("[terminal] enabled"))
    );

    if !has_tmux() {
        return;
    }
    let open = launcher("launch-on", dir.clone(), true);
    let _cleanup = Cleanup(open.tmux.clone());
    let (status, said) = send(open.clone(), "POST", "/v1/sessions/launch", body("claude")).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(
        said["session"]
            .as_str()
            .is_some_and(|s| s.ends_with("-claude")),
        "{said}"
    );
    assert_eq!(
        send(open.clone(), "POST", "/v1/sessions/launch", body("claude"))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        send(open.clone(), "POST", "/v1/sessions/launch", body("nope"))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(
            open.clone(),
            "POST",
            "/v1/sessions/launch",
            "{\"agent\":\"claude\"}".to_string()
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let extra = serde_json::json!({ "path": dir, "agent": "claude", "command": "rm" }).to_string();
    assert_eq!(
        send(open, "POST", "/v1/sessions/launch", extra).await.0,
        StatusCode::BAD_REQUEST
    );
}
