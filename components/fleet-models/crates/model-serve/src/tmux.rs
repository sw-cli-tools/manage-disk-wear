//! The tmux side: one session per server, named `model-<name>`.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use model_inventory::config::Server;

/// The tmux server model servers run on: the one the node's
/// terminals use, so a server's console shows up there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tmux {
    /// The `tmux` program.
    pub program: PathBuf,
    /// A private socket name (`tmux -L`), if any.
    pub socket: Option<String>,
}

/// What tmux says about one server's session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    /// The session name, `model-<name>`.
    pub session: String,
    /// Exit status, once the program has ended.
    pub exited: Option<i32>,
    /// Process id of the program.
    pub pid: Option<u32>,
    /// When the session was created, seconds since the epoch.
    pub created: Option<u64>,
}

/// The tmux session a server named `name` runs in.
pub fn session_name(name: &str) -> String {
    format!("model-{name}")
}

/// A tmux command on the configured server.
pub fn tmux(tmux: &Tmux, args: &[&str]) -> Result<std::process::Output, String> {
    let mut command = Command::new(&tmux.program);
    if let Some(socket) = &tmux.socket {
        command.args(["-L", socket]);
    }
    command
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", tmux.program.display()))
}

/// Every `model-*` session and the state of its program. No tmux
/// server running means no sessions, not an error.
pub fn observe(server: &Tmux) -> Result<Vec<Pane>, String> {
    let format = "#{session_name}|#{pane_dead}|#{pane_dead_status}|#{pane_pid}|#{session_created}";
    let output = tmux(server, &["list-panes", "-a", "-F", format])?;
    let text = String::from_utf8_lossy(&output.stdout);
    let panes = text.lines().filter_map(|line| {
        let fields: Vec<&str> = line.split('|').collect();
        let [session, dead, status, pid, created] = fields[..] else {
            return None;
        };
        session.starts_with("model-").then(|| Pane {
            session: session.to_string(),
            exited: (dead == "1").then(|| status.parse().unwrap_or(-1)),
            pid: pid.parse().ok(),
            created: created.parse().ok(),
        })
    });
    Ok(panes.collect())
}

/// Start `server` in a new detached session. The pane stays when
/// the program ends, so a failed start can be read in its
/// console. The caller has checked that no session of that name
/// exists.
pub fn start(server: &Tmux, definition: &Server) -> Result<(), String> {
    // tmux reads an argument ending in ";" as a command separator.
    if definition.args.iter().any(|a| a.ends_with(';')) {
        return Err("an argument that ends with \";\" cannot be passed through tmux".to_string());
    }
    let session = session_name(&definition.name);
    let target = format!("={session}:");
    let program = definition.program.to_string_lossy().into_owned();
    let cwd = definition
        .cwd
        .as_ref()
        .map(|c| c.to_string_lossy().into_owned());
    let env: Vec<String> = definition
        .env
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    let mut args = vec!["new-session", "-d", "-s", &session, "-x", "200", "-y", "50"];
    if let Some(cwd) = &cwd {
        args.extend(["-c", cwd]);
    }
    for pair in &env {
        args.extend(["-e", pair]);
    }
    args.extend(["--", &program]);
    args.extend(definition.args.iter().map(String::as_str));
    // One tmux invocation: the option is set before the program
    // can end and take the session with it.
    args.extend([";", "set-option", "-t", &target, "remain-on-exit", "on"]);
    let output = tmux(server, &args)?;
    if !output.status.success() {
        return Err(format!(
            "tmux could not start {session}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    // tmux can exit 0 without a session (ISSUE-13): look.
    let exact = format!("={session}");
    match tmux(server, &["has-session", "-t", &exact])?
        .status
        .success()
    {
        true => Ok(()),
        false => Err(format!(
            "tmux reported no error, but there is no session {session} afterwards"
        )),
    }
}

/// End a server's session, and with it the program.
pub fn stop(server: &Tmux, name: &str) -> Result<(), String> {
    let target = format!("={}", session_name(name));
    let output = tmux(server, &["kill-session", "-t", &target])?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!(
            "tmux could not stop {}: {}",
            session_name(name),
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}
