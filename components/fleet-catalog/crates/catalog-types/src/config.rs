//! Per-node configuration (`config/node.toml`): which node this
//! is and where its project checkouts live. The example file at
//! the repository root doubles as a test fixture.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The whole of `config/node.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct NodeConfig {
    /// Identity of this node.
    pub node: NodeSection,
    /// Where and how to look for project checkouts.
    pub scan: ScanConfig,
    /// Where this node's wear snapshots are; optional.
    #[serde(default)]
    pub wear: Option<WearSection>,
    /// How `fleetctl serve` listens; defaults to loopback.
    #[serde(default)]
    pub serve: ServeSection,
    /// Where `fleetctl clean` logs what it deletes.
    #[serde(default)]
    pub clean: CleanSection,
    /// Hub mode: which node managers to pull and serve; off by
    /// default.
    #[serde(default)]
    pub hub: crate::hub::HubSection,
    /// Browser terminals on this node; off by default.
    #[serde(default)]
    pub terminal: TerminalSection,
    /// Where this node's models configuration is; optional.
    #[serde(default)]
    pub models: Option<ModelsSection>,
    /// Where the status thresholds are; optional.
    #[serde(default)]
    pub status: Option<StatusSection>,
    /// How `fleetctl update` rebuilds this node; without it the node
    /// cannot update itself.
    #[serde(default)]
    pub update: Option<UpdateSection>,
}

/// `fleetctl update` and the console's Update button: where this
/// node's checkout and builds are, and what may start an update.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSection {
    /// The node's checkout of this repository.
    pub repo: PathBuf,
    /// The `cargo` program; a service gets no `~/.cargo/bin` on its
    /// `PATH`, so give the full path.
    pub cargo: PathBuf,
    /// The directory holding the versioned builds and `current`.
    pub install: PathBuf,
    /// Whether an update may be started over HTTP (the console). Off
    /// unless set: without it only `fleetctl update` on the node does.
    #[serde(default)]
    pub remote: bool,
}

/// Points at the thresholds the status indicators are judged by
/// (`config/status.toml`, `docs/features.md` STA-5). Without it
/// the built-in defaults apply.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StatusSection {
    /// The thresholds file.
    #[serde(default)]
    pub thresholds: Option<PathBuf>,
    /// Where the node manager keeps its free-space history, for
    /// trend lines (STA-10). Default `state/space-history.toml`.
    #[serde(default)]
    pub space_history: Option<PathBuf>,
}

/// Points at this node's models configuration
/// (`config/models.toml`: model roots, kinds, GPU settings;
/// `docs/features.md` LLM-1). Without it the node reports no
/// model inventory.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModelsSection {
    /// The models configuration file.
    pub config: PathBuf,
}

/// Whether and how this node manager serves terminals
/// (`docs/features.md` PTY-1..4). A terminal is a shell as the
/// user running `fleetctl serve`, so it is off unless enabled.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TerminalSection {
    /// Whether `/v1/terminal` is served and sessions may be
    /// declared over HTTP.
    pub enabled: bool,
    /// The `tmux` program; `None` means `tmux` on the PATH.
    pub tmux: Option<PathBuf>,
    /// A private tmux socket name (`tmux -L`); `None` uses the
    /// user's default server, so sessions started over SSH show.
    pub tmux_socket: Option<String>,
    /// The shell used when tmux is absent; `None` means `$SHELL`.
    pub shell: Option<PathBuf>,
}

/// Settings of `fleetctl clean`.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CleanSection {
    /// The TOML log every deletion is appended to.
    pub audit_log: PathBuf,
    /// Whether the node manager may delete build output on a
    /// request over HTTP (the console's cleanup). Off unless set:
    /// without it only `fleetctl clean` on the node deletes.
    pub remote: bool,
}

impl Default for CleanSection {
    fn default() -> Self {
        Self {
            audit_log: PathBuf::from("state/clean-audit.toml"),
            remote: false,
        }
    }
}

/// How the node manager (`fleetctl serve`) listens.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ServeSection {
    /// Address and port to bind.
    pub bind: String,
    /// File holding the bearer token clients must send. Without
    /// one the server only binds to a loopback address.
    pub token_file: Option<PathBuf>,
    /// Seconds between background scans.
    pub refresh_secs: u64,
    /// PEM certificate chain to serve HTTPS with; needs `tls_key`.
    pub tls_cert: Option<PathBuf>,
    /// PEM private key of `tls_cert`.
    pub tls_key: Option<PathBuf>,
}

impl Default for ServeSection {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1:7600".to_string(),
            token_file: None,
            refresh_secs: 300,
            tls_cert: None,
            tls_key: None,
        }
    }
}

/// Where this node's wear snapshots are.
#[derive(Debug, Clone, Deserialize)]
pub struct WearSection {
    /// The `wear-telemetry` snapshot store directory.
    pub snapshots: PathBuf,
    /// Days of history the wear rate is taken over; 30 when
    /// not given.
    #[serde(default)]
    pub rate_window_days: Option<f64>,
}

/// Identity of this node.
#[derive(Debug, Clone, Deserialize)]
pub struct NodeSection {
    /// Stable fleet name (for example `large12`).
    pub name: String,
    /// Role in the fleet (`arch`, `mac`, `cloud`); optional.
    #[serde(default)]
    pub role: Option<String>,
}

/// Where and how to look for project checkouts.
#[derive(Debug, Clone, Deserialize)]
pub struct ScanConfig {
    /// Directories searched for git repositories.
    pub roots: Vec<PathBuf>,
    /// How many directory levels below a root to search.
    #[serde(default = "default_max_depth")]
    pub max_depth: u32,
    /// Directory names never entered while searching (hidden
    /// directories are always skipped).
    #[serde(default = "default_skip")]
    pub skip: Vec<String>,
}

/// Why a node configuration could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file could not be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// File that failed.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// The file is not valid TOML for this schema.
    #[error("cannot parse {path}: {source}")]
    Parse {
        /// File that failed.
        path: PathBuf,
        /// Underlying TOML error.
        source: Box<toml::de::Error>,
    },
    /// The file parses but a value in it cannot be used.
    #[error("{path}: {why}")]
    Invalid {
        /// File that failed.
        path: PathBuf,
        /// Which key, and what is wrong with it.
        why: String,
    },
}

/// Load and validate a node configuration file.
pub fn load(path: &Path) -> Result<NodeConfig, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let config: NodeConfig = toml::from_str(&text).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source: Box::new(source),
    })?;
    // tmux -L takes a name and puts the socket in its own
    // directory; given a path it starts nothing (ISSUE-13).
    let plain = |name: &str| {
        let allowed = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        !name.is_empty() && name.chars().all(allowed)
    };
    match config.terminal.tmux_socket.as_deref() {
        Some(name) if !plain(name) => Err(ConfigError::Invalid {
            path: path.to_path_buf(),
            why: format!(
                "[terminal] tmux_socket = {name:?} must be a socket name (letters, digits, '.', '_', '-'), not a path"
            ),
        }),
        _ => Ok(config),
    }
}

fn default_max_depth() -> u32 {
    6
}

fn default_skip() -> Vec<String> {
    vec!["target".to_string(), "node_modules".to_string()]
}
