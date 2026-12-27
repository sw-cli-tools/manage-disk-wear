//! What a terminal runs: `tmux new-session -A` for a named
//! session, or a login shell when tmux is absent.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How this node serves terminals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Whether terminals are served at all.
    pub enabled: bool,
    /// The `tmux` program.
    pub tmux: PathBuf,
    /// A private tmux socket name (`tmux -L`), if any.
    pub tmux_socket: Option<String>,
    /// The shell used when tmux is absent.
    pub shell: PathBuf,
}

/// One program to start on a PTY.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// Program to run.
    pub program: PathBuf,
    /// Its arguments, one per element; never a shell string.
    pub args: Vec<String>,
    /// Directory it starts in.
    pub cwd: PathBuf,
    /// The tmux session it attaches to; `None` for a bare shell.
    pub session: Option<String>,
    /// Whether the session outlives this terminal.
    pub persistent: bool,
}

/// A tmux session name from any text: tmux gives `.` and `:` a
/// meaning in names, so everything but letters, digits, `-` and
/// `_` becomes `_`. Never empty.
pub fn session_name(raw: &str) -> String {
    let name: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    if name.is_empty() {
        "console".to_string()
    } else {
        name
    }
}

/// The arguments that select this node's tmux server.
pub fn tmux_base(settings: &Settings) -> Vec<String> {
    match &settings.tmux_socket {
        Some(socket) => vec!["-L".to_string(), socket.clone()],
        None => Vec::new(),
    }
}

/// This node's tmux as the session catalog addresses it.
pub fn tmux_of(settings: &Settings) -> session_catalog::Tmux {
    session_catalog::Tmux {
        program: settings.tmux.clone(),
        socket: settings.tmux_socket.clone(),
    }
}

/// Whether the configured tmux can be run.
pub fn tmux_available(settings: &Settings) -> bool {
    Command::new(&settings.tmux)
        .arg("-V")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Decide what to run. With tmux: attach to `session`, creating
/// it in `cwd` if it does not exist; the default session name is
/// the directory name. Without tmux: a login shell in `cwd`,
/// marked not persistent; a request for a named session is an
/// error then, because there is nothing to attach to.
pub fn plan(
    settings: &Settings,
    tmux_ok: bool,
    session: Option<&str>,
    cwd: &Path,
) -> Result<Launch, String> {
    if !tmux_ok {
        return match session {
            Some(name) => Err(format!(
                "cannot attach session {name:?}: tmux ({}) is not available on this node",
                settings.tmux.display()
            )),
            None => Ok(Launch {
                program: settings.shell.clone(),
                args: vec!["-l".to_string()],
                cwd: cwd.to_path_buf(),
                session: None,
                persistent: false,
            }),
        };
    }
    let directory = cwd.file_name().map(|n| n.to_string_lossy().into_owned());
    let name = session_name(session.or(directory.as_deref()).unwrap_or(""));
    let mut args = tmux_base(settings);
    args.extend(["new-session", "-A", "-s", &name, "-c"].map(String::from));
    args.push(cwd.to_string_lossy().into_owned());
    Ok(Launch {
        program: settings.tmux.clone(),
        args,
        cwd: cwd.to_path_buf(),
        session: Some(name),
        persistent: true,
    })
}
