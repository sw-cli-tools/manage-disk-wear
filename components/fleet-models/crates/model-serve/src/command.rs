//! `fleetctl servers` and `fleetctl server start|stop`, and the
//! start and stop rules the HTTP routes share.

use std::process::{Command, Stdio};

use crate::status::{ServerList, Servers, State};

/// Memory a process holds (resident set), from `ps`.
pub fn resident(pid: u32) -> Option<u64> {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let kib: u64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .ok()?;
    Some(kib * 1024)
}

/// Start (`true`) or stop the server named `name`. Blocking.
/// `Err((status, why))` carries the HTTP status that fits: 404
/// for an unknown name, 409 when it already runs or does not
/// run, 500 when tmux fails. A server whose program has ended is
/// started afresh.
pub fn act(servers: &Servers, name: &str, start: bool) -> Result<(), (u16, String)> {
    let definitions = &servers.definitions;
    let index = definitions.iter().position(|d| d.name == name);
    let Some(index) = index.filter(|i| crate::status::unusable(definitions, *i).is_none()) else {
        return Err((404, format!("no model server named {name:?} on this node")));
    };
    let session = crate::tmux::session_name(name);
    let panes = crate::tmux::observe(&servers.tmux).map_err(|why| (500, why))?;
    let pane = panes.iter().find(|p| p.session == session);
    match (start, pane) {
        (true, Some(pane)) if pane.exited.is_none() => {
            Err((409, format!("{name} is already running")))
        }
        (false, None) => Err((409, format!("{name} is not running"))),
        (false, Some(_)) => crate::tmux::stop(&servers.tmux, name).map_err(|why| (500, why)),
        (true, ended) => {
            if ended.is_some() {
                crate::tmux::stop(&servers.tmux, name).map_err(|why| (500, why))?;
            }
            crate::tmux::start(&servers.tmux, &definitions[index]).map_err(|why| (500, why))
        }
    }
}

/// `fleetctl server start|stop <name>`. Exit 0: done; 1: refused
/// (already running, not running) or tmux failed; 2: no such
/// server.
pub fn run_act(servers: &Servers, name: &str, start: bool) -> i32 {
    match act(servers, name, start) {
        Ok(()) => {
            let session = crate::tmux::session_name(name);
            match start {
                true => println!("started {name} in tmux session {session}"),
                false => println!("stopped {name}"),
            }
            0
        }
        Err((status, why)) => {
            eprintln!("fleetctl: {why}");
            if status == 404 { 2 } else { 1 }
        }
    }
}

/// `fleetctl servers`: print every server and its state as
/// `format` (`human`, `toml` or `json`). Exit 0: printed; 1:
/// printed, and a server is failing or a definition is unusable;
/// 2: could not print.
pub fn run_list(servers: &Servers, format: &str) -> i32 {
    let list = crate::list(servers);
    let text = match format {
        "json" => serde_json::to_string_pretty(&list).map_err(|e| e.to_string()),
        "toml" => toml::to_string(&list).map_err(|e| e.to_string()),
        _ => Ok(table(&list)),
    };
    match text {
        Ok(text) => println!("{}", text.trim_end()),
        Err(why) => {
            eprintln!("fleetctl: cannot print the servers: {why}");
            return 2;
        }
    }
    for problem in &list.problems {
        eprintln!("fleetctl: {problem}");
    }
    let failing = list.servers.iter().any(|s| s.state == State::Failing);
    i32::from(failing || !list.problems.is_empty())
}

/// The human form: one line per server, reasons indented.
pub fn table(list: &ServerList) -> String {
    if list.servers.is_empty() {
        return "no model servers are defined in the models configuration".to_string();
    }
    let gib = |bytes: Option<u64>| {
        bytes.map_or_else(
            || "n/a".to_string(),
            |b| format!("{:.1} GiB", b as f64 / 1_073_741_824.0),
        )
    };
    let or_dash = |value: Option<String>| value.unwrap_or_else(|| "-".to_string());
    let width = list.servers.iter().map(|s| s.name.len()).max().unwrap_or(0);
    let mut lines = Vec::new();
    for server in &list.servers {
        let state = serde_json::to_value(server.state).ok();
        let state = state
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        let mut line = format!(
            "{:<width$}  {:<8}  port {:<5}  pid {:<7}",
            server.name,
            state,
            or_dash(server.port.map(|p| p.to_string())),
            or_dash(server.pid.map(|p| p.to_string())),
        );
        if server.pid.is_some() {
            let up = server.uptime_seconds.unwrap_or(0);
            line.push_str(&format!(
                "  up {}h{:02}m  memory {}  GPU memory {}",
                up / 3600,
                up % 3600 / 60,
                gib(server.memory_bytes),
                gib(server.gpu_memory_bytes)
            ));
        }
        lines.push(line.trim_end().to_string());
        lines.extend(server.detail.iter().map(|why| format!("  {why}")));
    }
    lines.join("\n")
}
