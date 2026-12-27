//! `config/models.toml`: where this node keeps models, what
//! kinds they are, and how GPUs are read. One file per node,
//! named by `[models] config` in the node configuration.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::entry::Kind;

/// The whole file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelsConfig {
    /// Directories that hold models.
    pub roots: Vec<Root>,
    /// Kinds by path, first match wins; checked before a root's
    /// own kind.
    pub rules: Vec<Rule>,
    /// GPU telemetry settings.
    pub gpu: GpuSection,
    /// Model servers this node can run.
    pub servers: Vec<Server>,
    /// Who may start and stop them.
    pub control: ControlSection,
    /// Agent CLIs a session can be launched with on this node.
    pub agents: Vec<Agent>,
    /// Models a launched agent can be pointed at.
    pub endpoints: Vec<Endpoint>,
}

/// An agent CLI that can be launched in a checkout
/// (`docs/features.md` PTY-5). Started as `program` with `args`,
/// one argument per element, never through a shell. In `args`
/// and `env` values, `{model}` and `{url}` stand for the chosen
/// endpoint's model and URL.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    /// The CLI's name as the session catalog shows it (`claude`,
    /// `codex`, `opencode`, ...): letters, digits, `-` and `_`.
    pub name: String,
    /// The program to run.
    pub program: PathBuf,
    /// Its arguments, one per element.
    #[serde(default)]
    pub args: Vec<String>,
    /// Environment variables added for it.
    #[serde(default)]
    pub env: std::collections::BTreeMap<String, String>,
}

/// A model an agent can work with, and who serves it
/// (`docs/features.md` CAT-6): a cloud provider, or a model
/// server on a fleet node.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    /// Short name shown in the launch dialog.
    pub name: String,
    /// The model name given to the agent and declared for the
    /// session; default: `name`. For a local model, use the
    /// model server's name so the session shows under it.
    #[serde(default)]
    pub model: Option<String>,
    /// Who serves it.
    #[serde(default)]
    pub provider: Option<String>,
    /// Where it runs: `cloud`, or a fleet node name.
    #[serde(default)]
    pub runs_on: Option<String>,
    /// Its API URL, for agents that take one (`{url}`).
    #[serde(default)]
    pub url: Option<String>,
    /// The agents that can use it; empty means any.
    #[serde(default)]
    pub agents: Vec<String>,
    /// Environment variables added to an agent launched with it.
    /// Not served over HTTP; still, keep keys out of this file.
    #[serde(default)]
    pub env: std::collections::BTreeMap<String, String>,
}

/// One model server this node can run (`docs/features.md`
/// LLM-3). It is started as `program` with `args`, one argument
/// per element, never through a shell.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    /// Short name: letters, digits, `-` and `_`. The tmux session
    /// it runs in is `model-<name>`.
    pub name: String,
    /// The program to run.
    pub program: PathBuf,
    /// Its arguments, one per element.
    #[serde(default)]
    pub args: Vec<String>,
    /// Directory to start it in; default: the home directory.
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    /// Environment variables added for it.
    #[serde(default)]
    pub env: std::collections::BTreeMap<String, String>,
    /// The model it serves, as the inventory lists it; shown, not
    /// passed to the program.
    #[serde(default)]
    pub model: Option<PathBuf>,
    /// The local port it listens on.
    #[serde(default)]
    pub port: Option<u16>,
    /// A plain `http://` URL that answers 2xx once it is ready.
    #[serde(default)]
    pub health_url: Option<String>,
    /// Memory it is expected to hold, in MiB; shown beside what
    /// it holds.
    #[serde(default)]
    pub expected_memory_mib: Option<u64>,
    /// Seconds after a start during which a failing health check
    /// means "starting", not "failing".
    #[serde(default = "default_start_secs")]
    pub start_secs: u64,
}

/// The `[control]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ControlSection {
    /// Whether the node manager may start and stop servers on a
    /// request over HTTP (the console). Off unless set: without
    /// it only `fleetctl server` on the node does.
    pub remote: bool,
}

/// One directory tree of models.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Root {
    /// The directory.
    pub path: PathBuf,
    /// The kind of every model under it, unless a rule says
    /// otherwise; unset means unknown.
    #[serde(default)]
    pub kind: Option<Kind>,
    /// Directory levels searched below the root.
    #[serde(default = "default_depth")]
    pub max_depth: u32,
}

/// "A model whose path contains this text is of this kind."
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Text looked for in the model's path, ignoring case.
    pub contains: String,
    /// The kind it declares.
    pub kind: Kind,
}

/// The `[gpu]` section.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GpuSection {
    /// The `nvidia-smi` program.
    pub nvidia_smi: PathBuf,
}

impl Default for GpuSection {
    fn default() -> Self {
        Self {
            nvidia_smi: PathBuf::from("nvidia-smi"),
        }
    }
}

/// Default grace period of a starting server.
fn default_start_secs() -> u64 {
    120
}

/// Default search depth below a root.
fn default_depth() -> u32 {
    8
}

/// Load and parse the file.
pub fn load(path: &Path) -> Result<ModelsConfig, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read models configuration {}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}
