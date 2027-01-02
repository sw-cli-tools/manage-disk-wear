//! Format from file names; kind from the configuration.

use std::collections::BTreeSet;
use std::path::Path;

use crate::config::{ModelsConfig, Root};
use crate::entry::Kind;

/// The weight format a standalone file's name shows, if it is a
/// model file at all. A bare `.bin` says nothing, except
/// whisper.cpp's `ggml-*.bin`.
pub fn file_format(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, ext)| ext)?;
    match ext {
        "gguf" => Some("gguf"),
        "safetensors" => Some("safetensors"),
        "onnx" => Some("onnx"),
        "pt" | "pth" => Some("pytorch"),
        "bin" if lower.starts_with("ggml-") => Some("ggml"),
        _ => None,
    }
}

/// The weight format of a file inside a model directory, where
/// more names are telling: `pytorch_model*.bin`, and `.npz`
/// weights (the older MLX layout).
pub fn bundled_format(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    match lower.rsplit_once('.').map(|(_, ext)| ext) {
        Some("bin") if lower.starts_with("pytorch_model") => Some("pytorch"),
        Some("npz") => Some("mlx"),
        _ => file_format(name),
    }
}

/// Formats joined for display; none known is `unknown`.
pub fn joined(formats: &BTreeSet<&'static str>) -> String {
    match formats.is_empty() {
        true => "unknown".to_string(),
        false => formats.iter().copied().collect::<Vec<_>>().join("+"),
    }
}

/// A model's kind: the first rule whose text its path contains,
/// else its root's kind, else unknown.
pub fn kind(config: &ModelsConfig, root: &Root, path: &Path) -> Kind {
    let text = path.to_string_lossy().to_lowercase();
    config
        .rules
        .iter()
        .find(|rule| !rule.contains.is_empty() && text.contains(&rule.contains.to_lowercase()))
        .map(|rule| rule.kind)
        .or(root.kind)
        .unwrap_or(Kind::Unknown)
}
