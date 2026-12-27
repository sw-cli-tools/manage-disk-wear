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
