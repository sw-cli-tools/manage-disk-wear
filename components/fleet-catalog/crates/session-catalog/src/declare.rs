//! Declarations: what a person or an agent says a session runs.
//! Stored as tmux session options, so they end with the session.

use std::process::Stdio;

use catalog_types::SessionAgent;
use serde::Deserialize;

use crate::list::Tmux;

/// The tmux session options a declaration is stored in, in the
/// order of `Declaration::fields`.
pub const OPTIONS: [&str; 5] = [
    "@fleet_cli",
    "@fleet_model",
    "@fleet_provider",
    "@fleet_runs_on",
    "@fleet_note",
];

/// What to declare for one session. A declaration replaces the
/// previous one whole: a field left out or empty is cleared.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Declaration {
    /// Agent CLI.
    pub cli: Option<String>,
    /// Model name.
    pub model: Option<String>,
    /// Who serves the model.
    pub provider: Option<String>,
    /// Where the model runs: `cloud` or a node name.
    pub runs_on: Option<String>,
    /// Free text.
    pub note: Option<String>,
}

impl Declaration {
    /// The fields in `OPTIONS` order, each checked: trimmed, at
    /// most 80 characters (200 for the note), one line, without
    /// the list separator. Empty becomes `None`.
    pub fn fields(&self) -> Result<[Option<String>; 5], String> {
        let given = [
            (&self.cli, "cli", 80),
            (&self.model, "model", 80),
            (&self.provider, "provider", 80),
            (&self.runs_on, "runs_on", 80),
            (&self.note, "note", 200),
        ];
        let mut out: [Option<String>; 5] = Default::default();
        for (slot, (value, name, limit)) in out.iter_mut().zip(given) {
            let text = value.as_deref().unwrap_or("").trim();
            if text.chars().count() > limit {
                return Err(format!("{name} is longer than {limit} characters"));
            }
            if text.chars().any(char::is_control) || text.contains(crate::list::SEP) {
                return Err(format!("{name} must be one line of plain text"));
            }
            *slot = (!text.is_empty()).then(|| text.to_string());
        }
        Ok(out)
    }
}

/// Store a declaration on an existing tmux session. Blocking.
pub fn apply(tmux: &Tmux, session: &str, declaration: &Declaration) -> Result<(), String> {
    let fields = declaration.fields()?;
    // "=" asks tmux for this exact name, not a prefix match.
    let target = format!("={session}");
    let run = |args: &[&str]| {
        tmux.command()
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("cannot run {}: {e}", tmux.program.display()))
    };
    if !run(&["has-session", "-t", &target])?.success() {
        return Err(format!("no tmux session named {session:?} on this node"));
    }
    // set-option wants a window-style target: the trailing colon.
    let target = format!("={session}:");
    for (option, value) in OPTIONS.iter().zip(&fields) {
        let done = match value {
            Some(value) => run(&["set-option", "-t", &target, option, value])?.success(),
            // Clearing an option that is not set is not a failure.
            None => run(&["set-option", "-u", "-t", &target, option]).is_ok(),
        };
        if !done {
            return Err(format!("tmux refused to set {option} on {session:?}"));
        }
    }
    Ok(())
}

/// One session's agent: declared fields first, then what was
/// detected for the CLI and model nobody declared. `None` when
/// nothing is known. A detected model is only kept when it
/// belongs to the CLI shown: a declared CLI that differs from the
/// detected one drops the detected model.
pub fn merge(
    declared: [Option<String>; 5],
    detected: Option<(String, Option<String>)>,
) -> Option<SessionAgent> {
    let any_declared = declared.iter().any(Option::is_some);
    let [cli, model, provider, runs_on, note] = declared;
    let (seen_cli, seen_model) = detected.map_or((None, None), |(c, m)| (Some(c), m));
    let same_cli = cli.is_none() || cli == seen_cli;
    let agent = SessionAgent {
        model: model.or(seen_model.filter(|_| same_cli)),
        cli: cli.or(seen_cli),
        provider,
        runs_on,
        note,
        declared: any_declared,
    };
    (agent != SessionAgent::default()).then_some(agent)
}

/// The tmux session this process runs in, for `fleetctl declare`
/// without a session name. Blocking.
pub fn current(tmux: &Tmux) -> Result<String, String> {
    let inside = std::env::var("TMUX").unwrap_or_default();
    let pane = std::env::var("TMUX_PANE").unwrap_or_default();
    session_of(tmux, &inside, &pane)
}

/// The session of pane `pane` (`$TMUX_PANE`) given `$TMUX`
/// (`socket-path,pid,index`). Refused outside tmux, and when the
/// pane's tmux server is not the one this node's configuration
/// names: the declaration would land on another server's session.
pub fn session_of(tmux: &Tmux, inside: &str, pane: &str) -> Result<String, String> {
    let socket_path = inside.split(',').next().unwrap_or("");
    if socket_path.is_empty() || pane.is_empty() {
        return Err("not inside tmux: name the session with --session".to_string());
    }
    let here = socket_path.rsplit('/').next().unwrap_or("");
    let configured = tmux.socket.as_deref().unwrap_or("default");
    if here != configured {
        return Err(format!(
            "this terminal's tmux server ({here}) is not the one this node's configuration names ({configured}): fix [terminal] tmux_socket or use --session"
        ));
    }
    let output = tmux
        .command()
        .args(["display-message", "-p", "-t", pane, "#{session_name}"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", tmux.program.display()))?;
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || name.is_empty() {
        return Err("tmux did not name the current session: use --session".to_string());
    }
    Ok(name)
}
