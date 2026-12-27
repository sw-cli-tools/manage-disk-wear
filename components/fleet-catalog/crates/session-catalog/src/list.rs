//! The tmux sessions of this node (PTY-3, CAT-3), including ones
//! started outside the console: working directory and foreground
//! command of each session's active pane, and its agent.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use catalog_types::config::TerminalSection;
use catalog_types::{Session, SessionList};

/// Separates the fields of one pane line. tmux replaces control
/// characters such as tabs in its output, so this is printable.
pub const SEP: &str = "~|~";

/// The fields asked of tmux for every pane, in order; the five
/// declaration options follow them.
const FIELDS: [&str; 8] = [
    "#{session_name}",
    "#{session_attached}",
    "#{session_windows}",
    "#{window_active}",
    "#{pane_active}",
    "#{pane_current_path}",
    "#{pane_current_command}",
    "#{pane_tty}",
];

/// How to reach this node's tmux server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tmux {
    /// The `tmux` program.
    pub program: PathBuf,
    /// A private socket name (`tmux -L`), if any.
    pub socket: Option<String>,
}

impl Tmux {
    /// The tmux of a node's `[terminal]` section.
    pub fn of(section: &TerminalSection) -> Self {
        Self {
            program: section.tmux.clone().unwrap_or_else(|| "tmux".into()),
            socket: section.tmux_socket.clone(),
        }
    }

    /// A tmux command aimed at this server; add the subcommand.
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        if let Some(socket) = &self.socket {
            command.args(["-L", socket]);
        }
        command
    }
}

/// Ask tmux for its sessions and `ps` for what runs in them.
/// Blocking. No tmux, or no tmux server running, is an empty
/// list, not an error; without `ps` nothing is detected.
pub fn list(tmux: &Tmux) -> SessionList {
    let options = crate::declare::OPTIONS.map(|option| format!("#{{{option}}}"));
    let format = [&FIELDS.map(String::from)[..], &options[..]]
        .concat()
        .join(SEP);
    let panes = tmux
        .command()
        .args(["list-panes", "-a", "-F", &format])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(panes) = panes else {
        return SessionList::default();
    };
    let processes = Command::new("ps")
        .args(["-A", "-o", "tty=,stat=,args="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default();
    SessionList {
        tmux: true,
        terminals: false,
        sessions: parse(&String::from_utf8_lossy(&panes.stdout), &processes),
    }
}

/// Sessions from `tmux list-panes -a` output (the `FIELDS`, then
/// the declaration options) and `ps -A -o tty=,stat=,args=`
/// output: for each session the active pane of the active window,
/// else its first pane. Lines that do not fit are skipped.
pub fn parse(panes: &str, processes: &str) -> Vec<Session> {
    let mut sessions: Vec<(bool, Session)> = Vec::new();
    for line in panes.lines() {
        // The path is the one field that may itself hold the
        // separator, so it is whatever lies between the first
        // five fields and the last seven.
        let fields: Vec<&str> = line.splitn(6, SEP).collect();
        let [name, attached, windows, window_active, pane_active, rest] = fields[..] else {
            continue;
        };
        let tail: Vec<&str> = rest.rsplitn(8, SEP).collect();
        let [note, runs_on, provider, model, cli, tty, command, cwd] = tail[..] else {
            continue;
        };
        let (Ok(attached), Ok(windows)) = (attached.parse(), windows.parse()) else {
            continue;
        };
        let known = |text: &str| (!text.is_empty()).then(|| text.to_string());
        let declared = [cli, model, provider, runs_on, note].map(known);
        let active = window_active == "1" && pane_active == "1";
        let session = Session {
            name: name.to_string(),
            attached,
            windows,
            cwd: known(cwd),
            command: known(command),
            agent: crate::declare::merge(declared, crate::detect::detect(processes, tty)),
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
