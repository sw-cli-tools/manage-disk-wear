//! The tmux sessions of this node (PTY-3), including ones started
//! outside the console, with the working directory and foreground
//! command of each session's active pane.

use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::command::{Settings, tmux_base};

/// Separates the fields of one pane line. tmux replaces control
/// characters such as tabs in its output, so this is printable.
const SEP: &str = "~|~";

/// The fields asked of tmux for every pane, in order.
const FIELDS: [&str; 7] = [
    "#{session_name}",
    "#{session_attached}",
    "#{session_windows}",
    "#{window_active}",
    "#{pane_active}",
    "#{pane_current_path}",
    "#{pane_current_command}",
];

/// One tmux session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Session name.
    pub name: String,
    /// How many clients are attached now.
    pub attached: u32,
    /// How many windows it has.
    pub windows: u32,
    /// Working directory of its active pane, if tmux knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Foreground command of its active pane, if tmux knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// The answer of `GET /v1/sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionList {
    /// Whether tmux can be run on this node at all.
    pub tmux: bool,
    /// Its sessions, by name; empty when no tmux server runs.
    pub sessions: Vec<Session>,
}

/// Ask tmux for its sessions. Blocking. No tmux, or no tmux
/// server running, is an empty list, not an error.
pub fn list(settings: &Settings) -> SessionList {
    let output = Command::new(&settings.tmux)
        .args(tmux_base(settings))
        .args(["list-panes", "-a", "-F", &FIELDS.join(SEP)])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(output) => SessionList {
            tmux: true,
            sessions: parse(&String::from_utf8_lossy(&output.stdout)),
        },
        Err(_) => SessionList {
            tmux: false,
            sessions: Vec::new(),
        },
    }
}

/// Sessions from `tmux list-panes -a` output in `FIELDS` order: for each
/// session the active pane of the active window, else its first
/// pane. Lines that do not fit are skipped.
pub fn parse(text: &str) -> Vec<Session> {
    let mut sessions: Vec<(bool, Session)> = Vec::new();
    for line in text.lines() {
        // The path is the one field that may itself hold the
        // separator, so it is whatever lies between the first
        // five fields and the last.
        let fields: Vec<&str> = line.splitn(6, SEP).collect();
        let [name, attached, windows, window_active, pane_active, rest] = fields[..] else {
            continue;
        };
        let Some((cwd, command)) = rest.rsplit_once(SEP) else {
            continue;
        };
        let (Ok(attached), Ok(windows)) = (attached.parse(), windows.parse()) else {
            continue;
        };
        let known = |text: &str| (!text.is_empty()).then(|| text.to_string());
        let active = window_active == "1" && pane_active == "1";
        let session = Session {
            name: name.to_string(),
            attached,
            windows,
            cwd: known(cwd),
            command: known(command),
        };
        match sessions.iter_mut().find(|(_, s)| s.name == name) {
            Some(slot) if active && !slot.0 => *slot = (true, session),
            Some(_) => {}
            None => sessions.push((active, session)),
        }
    }
    let mut sessions: Vec<Session> = sessions.into_iter().map(|(_, s)| s).collect();
    sessions.sort_by(|a, b| a.name.cmp(&b.name));
    sessions
}
