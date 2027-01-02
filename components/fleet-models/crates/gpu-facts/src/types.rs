//! What is reported about a node's GPUs.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The answer of `GET /v1/gpu` and `fleetctl gpu`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuFacts {
    /// Where the numbers come from (`nvidia-smi`); `None` when
    /// this node has no telemetry source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Why there is no telemetry, when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    /// Lines of the source's output that could not be read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// The GPUs, by index.
    #[serde(default)]
    pub gpus: Vec<Gpu>,
}

/// One GPU.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gpu {
    /// Index as the driver numbers it.
    pub index: u32,
    /// Product name.
    pub name: String,
    /// Driver's unique id; ties processes to GPUs.
    pub uuid: String,
    /// Percent of time the GPU was busy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utilization_percent: Option<u32>,
    /// Memory in use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_used_bytes: Option<u64>,
    /// Memory installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_total_bytes: Option<u64>,
    /// Core temperature, Celsius.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_c: Option<u32>,
    /// Power draw, watts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_watts: Option<f64>,
    /// Fields above that the driver does not report for this GPU.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported: Vec<String>,
    /// Compute processes holding memory on this GPU.
    #[serde(default)]
    pub processes: Vec<GpuProcess>,
}

/// One process using a GPU.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuProcess {
    /// Process id.
    pub pid: u32,
    /// Program, as the driver names it.
    pub name: String,
    /// GPU memory it holds, if the driver says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<u64>,
    /// The model being served, screen-scraped from the process
    /// tree; `None` when nothing names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Percent of the sample the GPU spent on this process, where
    /// the source measures it (Apple silicon).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy_percent: Option<f64>,
}

impl GpuProcess {
    /// The model an argument line serves: the token after
    /// `serve`, else after `--model`, else the `--model=` form.
    /// A rewritten title (`VLLM::EngineCore`) names nothing.
    pub fn model_from_args(args: &str) -> Option<String> {
        let tokens: Vec<&str> = args.split_whitespace().collect();
        for (index, token) in tokens.iter().enumerate() {
            let next = tokens
                .get(index + 1)
                .filter(|model| !model.starts_with("--"));
            if (*token == "serve" || *token == "--model")
                && let Some(model) = next
            {
                return Some((*model).to_owned());
            }
            if let Some(rest) = token.strip_prefix("--model=").filter(|r| !r.is_empty()) {
                return Some(rest.to_owned());
            }
        }
        None
    }

    /// The model an open file points at: a Hugging Face cache
    /// directory (`models--<org>--<name>`) names `org/name`; a
    /// weights file elsewhere names its directory.
    pub fn model_from_path(path: &str) -> Option<String> {
        for segment in path.split('/') {
            if let Some(rest) = segment.strip_prefix("models--")
                && let Some((org, name)) = rest.split_once("--")
            {
                return Some(format!("{org}/{name}"));
            }
        }
        let lower = path.to_lowercase();
        for extension in [".safetensors", ".gguf"] {
            if lower.ends_with(extension) {
                let file_name = Path::new(path).file_name()?.to_str()?.to_owned();
                let stem = file_name
                    .strip_suffix(extension)
                    .unwrap_or(&file_name)
                    .to_owned();
                // "model.safetensors" and its shards name nothing;
                // the directory does. A named weight file does.
                if stem.starts_with("model") || stem.starts_with("weights") {
                    return Path::new(path)
                        .parent()?
                        .file_name()?
                        .to_str()
                        .map(str::to_owned);
                }
                return Some(stem);
            }
        }
        None
    }
}
