//! Launching an agent session (`docs/features.md` PTY-5, CAT-6):
//! an agent CLI the models configuration defines, started in a
//! checkout in a new tmux session, with what it is and which
//! model it works with declared on the session from the start.
//! `GET /v1/agents` lists the choices; `POST /v1/sessions/launch`
//! starts one. The caller adds the token check.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use model_inventory::config::{Agent, Endpoint};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::tmux::{Tmux, tmux};

/// The tmux session options the session catalog reads a
/// declaration from: CLI, model, provider, where the model runs.
pub const DECLARED: [&str; 4] = [
    "@fleet_cli",
    "@fleet_model",
    "@fleet_provider",
    "@fleet_runs_on",
];

/// Resolves a path to a checkout the node's scan reports.
pub type Checkout = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// What launching needs.
#[derive(Clone)]
pub struct Launcher {
    /// Whether this node lets sessions be started over HTTP
    /// (`[terminal] enabled`).
    pub enabled: bool,
    /// The agent CLIs that can be launched.
    pub agents: Arc<[Agent]>,
    /// The models they can be pointed at.
    pub endpoints: Arc<[Endpoint]>,
    /// The tmux server sessions run on.
    pub tmux: Tmux,
    /// Which paths are checkouts.
    pub checkout: Checkout,
}

/// The body of `POST /v1/sessions/launch`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    /// The checkout to start in.
    pub path: String,
    /// The agent's name in the models configuration.
    pub agent: String,
    /// The endpoint's name, if a model is chosen.
    #[serde(default)]
    pub endpoint: Option<String>,
}

/// What a launch will run, and what it declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// The new tmux session: `<checkout directory>-<agent>`.
    pub session: String,
    /// The checkout.
    pub cwd: PathBuf,
    /// The program and its arguments, placeholders filled in.
    pub command: Vec<String>,
    /// Environment added for it, as `NAME=value`. Not served.
    #[serde(skip)]
    pub env: Vec<String>,
    /// CLI, model, provider, and where the model runs, in
    /// `DECLARED` order.
    pub declared: [Option<String>; 4],
}

/// Work out what `ask` would run. `Err((status, why))` carries
/// the HTTP status that fits: 404 for an unknown checkout, agent
/// or endpoint; 400 for a combination that cannot work.
pub fn plan(launcher: &Launcher, ask: &Ask) -> Result<Plan, (u16, String)> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let agent = launcher.agents.iter().find(|a| a.name == ask.agent);
    let agent = agent.filter(|a| !a.name.is_empty() && a.name.chars().all(plain));
    let agent =
        agent.ok_or_else(|| (404, format!("no agent named {:?} on this node", ask.agent)))?;
    let cwd = (launcher.checkout)(&ask.path).ok_or_else(|| {
        let why = format!("{} is not a checkout this node's scan reports", ask.path);
        (404, why)
    })?;
    let endpoint = match &ask.endpoint {
        Some(name) => {
            let found = launcher.endpoints.iter().find(|e| &e.name == name);
            let found =
                found.ok_or_else(|| (404, format!("no endpoint named {name:?} on this node")))?;
            if !found.agents.is_empty() && !found.agents.contains(&agent.name) {
                return Err((400, format!("{name} is not for {}", agent.name)));
            }
            Some(found)
        }
        None => None,
    };
    let model = endpoint.map(|e| e.model.clone().unwrap_or_else(|| e.name.clone()));
    let url = endpoint.and_then(|e| e.url.clone());
    let fill = |text: &str| -> Result<String, (u16, String)> {
        let mut out = text.to_string();
        for (mark, value, what) in [
            ("{model}", &model, "a model"),
            ("{url}", &url, "an endpoint with a url"),
        ] {
            if out.contains(mark) {
                let value = value.as_ref().ok_or_else(|| {
                    (
                        400,
                        format!(
                            "{} needs {what}: choose an endpoint that has one",
                            agent.name
                        ),
                    )
                })?;
                out = out.replace(mark, value);
            }
        }
        // tmux reads an argument ending in ";" as a separator.
        match out.ends_with(';') || out.chars().any(char::is_control) {
            true => Err((400, format!("{out:?} cannot be passed through tmux"))),
            false => Ok(out),
        }
    };
    let mut command = vec![fill(&agent.program.to_string_lossy())?];
    for arg in &agent.args {
        command.push(fill(arg)?);
    }
    let pairs = agent.env.iter().chain(endpoint.iter().flat_map(|e| &e.env));
    let env = pairs
        .map(|(k, v)| Ok(format!("{k}={}", fill(v)?)))
        .collect::<Result<_, (u16, String)>>()?;
    let dir = cwd
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let session: String = format!("{dir}-{}", agent.name)
        .chars()
        .map(|c| if plain(c) { c } else { '_' })
        .take(64)
        .collect();
    let provider = endpoint.and_then(|e| e.provider.clone());
    let runs_on = endpoint.and_then(|e| e.runs_on.clone());
    let declared = [Some(agent.name.clone()), model.clone(), provider, runs_on];
    let declared = declared.map(|v| v.map(|text| fill(&text)).transpose());
    let [cli, model, provider, runs_on] = declared;
    Ok(Plan {
        session,
        cwd,
        command,
        env,
        declared: [cli?, model?, provider?, runs_on?],
    })
}

/// Start what `plan` describes. Blocking. Refused (409) when the
/// session already exists; an agent that ends at once (not
/// installed, a bad argument) is reported with its exit status
/// and leaves no session behind.
pub fn start(server: &Tmux, plan: &Plan) -> Result<(), (u16, String)> {
    let failed = |why: String| (500, why);
    let name = &plan.session;
    let (exact, target) = (format!("={name}"), format!("={name}:"));
    if tmux(server, &["has-session", "-t", &exact])
        .map_err(failed)?
        .status
        .success()
    {
        return Err((
            409,
            format!("a tmux session named {name} already exists on this node: open it instead"),
        ));
    }
    let cwd = plan.cwd.to_string_lossy().into_owned();
    let mut args = vec![
        "new-session",
        "-d",
        "-s",
        name,
        "-x",
        "200",
        "-y",
        "50",
        "-c",
        &cwd,
    ];
    for pair in &plan.env {
        args.extend(["-e", pair]);
    }
    args.push("--");
    args.extend(plan.command.iter().map(String::as_str));
    // Keep the pane if the agent ends, until it is seen to run.
    args.extend([";", "set-option", "-t", &target, "remain-on-exit", "on"]);
    let made = tmux(server, &args).map_err(failed)?;
    if !made.status.success() {
        return Err(failed(format!(
            "tmux could not start {name}: {}",
            String::from_utf8_lossy(&made.stderr).trim()
        )));
    }
    for (option, value) in DECLARED.iter().zip(&plan.declared) {
        if let Some(value) = value {
            tmux(server, &["set-option", "-t", &target, option, value]).map_err(failed)?;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    let seen = tmux(
        server,
        &[
            "list-panes",
            "-t",
            &target,
            "-F",
            "#{pane_dead}|#{pane_dead_status}",
        ],
    )
    .map_err(failed)?;
    let seen = String::from_utf8_lossy(&seen.stdout).trim().to_string();
    if seen == "0|" {
        // Running: from here the session ends when the agent does.
        tmux(
            server,
            &["set-option", "-t", &target, "remain-on-exit", "off"],
        )
        .map_err(failed)?;
        return Ok(());
    }
    let _ = tmux(server, &["kill-session", "-t", &exact]);
    let status = seen.strip_prefix("1|").unwrap_or("unknown");
    Err(failed(format!(
        "{} ended at once with status {status}: is it installed on this node and on the PATH of its tmux server?",
        plan.command[0]
    )))
}

/// The launch routes of a node manager.
pub fn router(launcher: Launcher) -> Router {
    Router::new()
        .route("/v1/agents", get(choices))
        .route("/v1/sessions/launch", post(launch))
        .with_state(launcher)
}

/// `GET /v1/agents`: what can be launched here. Environment
/// values are not served.
async fn choices(State(launcher): State<Launcher>) -> Response {
    let needs = |agent: &Agent, mark: &str| {
        let texts = agent.args.iter().chain(agent.env.values());
        texts
            .chain([&agent.program.to_string_lossy().into_owned()])
            .any(|t| t.contains(mark))
    };
    let agents: Vec<_> = launcher
        .agents
        .iter()
        .map(|a| {
            json!({
                "name": a.name, "program": a.program, "args": a.args,
                "needs_model": needs(a, "{model}"), "needs_url": needs(a, "{url}"),
            })
        })
        .collect();
    let endpoints: Vec<_> = launcher.endpoints.iter().map(|e| json!({
        "name": e.name, "model": e.model.as_ref().unwrap_or(&e.name), "provider": e.provider,
        "runs_on": e.runs_on, "url": e.url, "agents": e.agents,
    })).collect();
    Json(json!({ "enabled": launcher.enabled, "agents": agents, "endpoints": endpoints }))
        .into_response()
}

/// `POST /v1/sessions/launch`: start an agent session. The
/// answer is the plan that was started, or `{"error"}`.
async fn launch(
    State(launcher): State<Launcher>,
    body: Result<Json<Ask>, JsonRejection>,
) -> Response {
    let refuse = |status: u16, why: String| {
        let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(json!({ "error": why }))).into_response()
    };
    if !launcher.enabled {
        let why = "sessions cannot be started on this node: set [terminal] enabled = true in its node configuration";
        return refuse(403, why.to_string());
    }
    let ask = match body {
        Ok(Json(ask)) => ask,
        Err(rejection) => return refuse(400, rejection.body_text()),
    };
    let done = tokio::task::spawn_blocking(move || {
        let plan = plan(&launcher, &ask)?;
        start(&launcher.tmux, &plan).map(|()| plan)
    });
    match done.await {
        Ok(Ok(plan)) => Json(plan).into_response(),
        Ok(Err((status, why))) => refuse(status, why),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
