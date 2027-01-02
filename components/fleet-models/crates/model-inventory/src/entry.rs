//! The inventory types: TOML and JSON come from the same serde
//! definitions.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What a model is for. Only ever declared in the configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// An LLM used for coding.
    CodingLlm,
    /// A general chat LLM.
    ChatLlm,
    /// Text to speech.
    Tts,
    /// Text to image.
    TextToImage,
    /// Text to video.
    TextToVideo,
    /// Speech to text.
    SpeechToText,
    /// Embeddings.
    Embedding,
    /// Not declared.
    Unknown,
}

/// One downloaded model: a weight file, or a directory that
/// holds one model's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    /// A short name: the file or directory name, or `org/name`
    /// for a Hugging Face hub cache entry.
    pub name: String,
    /// The file or directory.
    pub path: PathBuf,
    /// Weight format from file names: `gguf`, `safetensors`,
    /// `onnx`, `pytorch`, `mlx`, `ggml`, several joined with
    /// `+`, or `unknown`.
    pub format: String,
    /// What it is for, as declared; `unknown` otherwise.
    pub kind: Kind,
    /// Bytes on disk of all its files.
    pub bytes: u64,
    /// How many files it has.
    pub files: u64,
    /// When its newest file was modified (RFC 3339), if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
}

/// The answer of `GET /v1/models` and `fleetctl models`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    /// False when this node has no models configuration.
    pub configured: bool,
    /// When the scan ended (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_at: Option<String>,
    /// Sum of the models' bytes.
    pub total_bytes: u64,
    /// Roots that could not be read, and the like.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// The models, largest first.
    #[serde(default)]
    pub models: Vec<Model>,
}
