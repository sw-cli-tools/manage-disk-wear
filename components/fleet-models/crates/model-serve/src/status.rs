//! What is reported about the servers, and how a state is
//! decided.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use model_inventory::ModelsConfig;
use model_inventory::config::Server;
use serde::{Deserialize, Serialize};

use crate::tmux::{Pane, Tmux, session_name};

/// How a server is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// No session: not running.
    Stopped,
    /// Running, not answering yet, and still within its start
    /// time.
    Starting,
    /// Running and its health check answers.
    Healthy,
    /// Its program ended, or it does not answer after its start
    /// time.
    Failing,
    /// Running, with nothing configured to check it by.
    Running,
}

/// One server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerStatus {
    /// Its name in the models configuration.
    pub name: String,
    /// The tmux session it runs in (its console).
    pub session: String,
    /// How it is doing.
    pub state: State,
    /// Why, when the state needs a reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The model it serves, as configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<PathBuf>,
    /// The port it listens on, as configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Process id, while running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// Seconds since it was started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uptime_seconds: Option<u64>,
    /// Memory its process holds (resident), if `ps` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<u64>,
    /// GPU memory its process holds, if the GPU source says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_memory_bytes: Option<u64>,
    /// Memory it is expected to hold, as configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_memory_bytes: Option<u64>,
}

/// The answer of `GET /v1/servers` and `fleetctl servers`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerList {
    /// False when this node has no models configuration.
    pub configured: bool,
    /// Whether servers may be started and stopped over HTTP.
    pub remote: bool,
    /// Definitions that cannot be used, tmux failures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// The servers, in configuration order.
    #[serde(default)]
    pub servers: Vec<ServerStatus>,
}

/// What is needed to run this node's servers.
#[derive(Debug, Clone)]
pub struct Servers {
    /// False when this node has no models configuration.
    pub configured: bool,
    /// The server definitions.
    pub definitions: Arc<[Server]>,
    /// The tmux server they run on.
    pub tmux: Tmux,
    /// Whether HTTP requests may start and stop them.
    pub remote: bool,
    /// The `nvidia-smi` program, for GPU memory per process.
    pub nvidia_smi: PathBuf,
    /// The agent CLIs a session can be launched with.
    pub agents: Arc<[model_inventory::config::Agent]>,
    /// The models a launched agent can be pointed at.
    pub endpoints: Arc<[model_inventory::config::Endpoint]>,
}

impl Servers {
    /// For a node with this models configuration (or none),
    /// running its servers on this tmux server.
    pub fn of(config: Option<&ModelsConfig>, tmux: Tmux) -> Self {
        let fallback = ModelsConfig::default();
        let settings = config.unwrap_or(&fallback);
        Self {
            configured: config.is_some(),
            definitions: settings.servers.clone().into(),
            tmux,
            remote: settings.control.remote,
            nvidia_smi: settings.gpu.nvidia_smi.clone(),
            agents: settings.agents.clone().into(),
            endpoints: settings.endpoints.clone().into(),
        }
    }
}

/// Why a definition cannot be used, if it cannot: its name must
/// be a plain word (it becomes a tmux session name and a URL
/// segment) and unique.
pub fn unusable(definitions: &[Server], index: usize) -> Option<String> {
    let name = &definitions[index].name;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(plain) {
        return Some(format!(
            "server name {name:?}: use letters, digits, - and _ only"
        ));
    }
    let first = definitions.iter().position(|d| &d.name == name);
    (first != Some(index)).then(|| format!("server name {name:?} is defined twice"))
}

/// The state of a server from what was seen. `answer` is its
/// health check: `None` when nothing is configured to check,
/// `Some(Err(why))` when it did not answer.
pub fn state(
    pane: Option<&Pane>,
    answer: Option<Result<(), String>>,
    uptime: Option<u64>,
    start_secs: u64,
) -> (State, Option<String>) {
    let Some(pane) = pane else {
        return (State::Stopped, None);
    };
    if let Some(status) = pane.exited {
        let why = format!("its program ended with status {status}; its console has the output");
        return (State::Failing, Some(why));
    }
    match answer {
        Some(Ok(())) => (State::Healthy, None),
        Some(Err(why)) if uptime.is_none_or(|up| up < start_secs) => (State::Starting, Some(why)),
        Some(Err(why)) => (State::Failing, Some(why)),
        None => {
            let why = "no health_url or port is configured to check it by";
            (State::Running, Some(why.to_string()))
        }
    }
}

/// Ask a running server whether it is ready: its `health_url`
/// if it has one, else whether its port accepts a connection.
pub fn check(definition: &Server) -> Option<Result<(), String>> {
    let wait = Duration::from_secs(2);
    if let Some(url) = &definition.health_url {
        let agent = ureq::AgentBuilder::new().timeout(wait).build();
        return Some(match agent.get(url).call() {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(code, _)) => Err(format!("{url} answered HTTP {code}")),
            Err(ureq::Error::Transport(t)) => Err(t.to_string()),
        });
    }
    let port = definition.port?;
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    Some(
        std::net::TcpStream::connect_timeout(&address, wait)
            .map(|_| ())
            .map_err(|e| format!("port {port} does not accept connections: {e}")),
    )
}

/// Every configured server and how it is doing now. Blocking:
/// asks tmux, each running server, `ps`, and the GPU source.
pub fn list(servers: &Servers) -> ServerList {
    let mut out = ServerList {
        configured: servers.configured,
        remote: servers.remote,
        ..ServerList::default()
    };
    let definitions = &servers.definitions;
    let panes = match definitions.is_empty() {
        true => Ok(Vec::new()),
        false => crate::tmux::observe(&servers.tmux),
    };
    let panes = panes.unwrap_or_else(|why| {
        out.problems.push(why);
        Vec::new()
    });
    let alive = panes.iter().any(|p| p.exited.is_none());
    let gpu = alive.then(|| gpu_facts::collect(&servers.nvidia_smi));
    let gpu_processes: Vec<_> = gpu
        .iter()
        .flat_map(|g| &g.gpus)
        .flat_map(|g| &g.processes)
        .collect();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for (index, definition) in definitions.iter().enumerate() {
        if let Some(why) = unusable(definitions, index) {
            out.problems.push(why);
            continue;
        }
        let session = session_name(&definition.name);
        let pane = panes.iter().find(|p| p.session == session);
        let running = pane.filter(|p| p.exited.is_none());
        let uptime = pane
            .and_then(|p| p.created)
            .map(|at| now.saturating_sub(at));
        let answer = running.and_then(|_| check(definition));
        let (state, detail) = state(pane, answer, uptime, definition.start_secs);
        let pid = running.and_then(|p| p.pid);
        let held: Vec<u64> = gpu_processes
            .iter()
            .filter(|p| Some(p.pid) == pid)
            .filter_map(|p| p.memory_bytes)
            .collect();
        out.servers.push(ServerStatus {
            name: definition.name.clone(),
            session,
            state,
            detail,
            model: definition.model.clone(),
            port: definition.port,
            pid,
            uptime_seconds: running.and(uptime),
            memory_bytes: pid.and_then(crate::command::resident),
            gpu_memory_bytes: (!held.is_empty()).then(|| held.iter().sum()),
            expected_memory_bytes: definition.expected_memory_mib.map(|mib| mib * 1024 * 1024),
        });
    }
    out
}
