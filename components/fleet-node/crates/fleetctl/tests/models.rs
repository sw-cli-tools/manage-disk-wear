//! `fleetctl models` and `fleetctl gpu` through the built binary.

use std::path::PathBuf;
use std::process::{Command, Output};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleetctl-models-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("models")).expect("scratch dir");
    dir
}

fn fleetctl(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fleetctl"))
        .args(args)
        .output()
        .expect("fleetctl runs")
}

/// A node configuration in `dir`, with or without `[models]`.
fn node_config(dir: &std::path::Path, models: Option<&str>) -> String {
    let file = dir.join("node.toml");
    let mut text = "[node]\nname = \"testnode\"\n[scan]\nroots = []\n".to_string();
    if let Some(models) = models {
        let models_file = dir.join("models.toml");
        std::fs::write(&models_file, models).expect("models configuration");
        text.push_str(&format!("[models]\nconfig = {models_file:?}\n"));
    }
    std::fs::write(&file, text).expect("node configuration");
    file.to_string_lossy().into_owned()
}

#[test]
fn models_lists_what_is_under_the_configured_roots() {
    let dir = scratch("list");
    std::fs::write(dir.join("models/qwen4-coder.gguf"), vec![b'x'; 4_096]).expect("model");
    std::fs::write(dir.join("models/readme.txt"), "not a model").expect("file");
    let models = format!(
        "[[roots]]\npath = {:?}\nkind = \"coding-llm\"\n",
        dir.join("models")
    );
    let config = node_config(&dir, Some(&models));

    let human = fleetctl(&["models", "--config", &config]);
    assert_eq!(human.status.code(), Some(0), "{human:?}");
    let text = String::from_utf8_lossy(&human.stdout);
    assert!(
        text.contains("4.0 KiB") && text.contains("gguf") && text.contains("coding-llm"),
        "{text}"
    );
    assert!(
        text.contains("total in 1 models") && !text.contains("readme"),
        "{text}"
    );

    let toml = fleetctl(&["models", "--config", &config, "--format", "toml"]);
    let text = String::from_utf8_lossy(&toml.stdout);
    assert!(
        text.contains("configured = true") && text.contains("[[models]]"),
        "{text}"
    );
    let json = fleetctl(&["models", "--config", &config, "--format", "json"]);
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json");
    assert_eq!(value["total_bytes"], 4_096);
}

#[test]
fn models_reports_bad_roots_and_missing_configuration() {
    let dir = scratch("bad");
    let config = node_config(&dir, Some("[[roots]]\npath = \"/nonexistent/models\"\n"));
    let out = fleetctl(&["models", "--config", &config]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("/nonexistent/models"));

    let config = node_config(&dir, None);
    let out = fleetctl(&["models", "--config", &config]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("[models]"));

    let config = node_config(&dir, Some("roots = 7\n"));
    assert_eq!(
        fleetctl(&["models", "--config", &config]).status.code(),
        Some(2)
    );
    assert_eq!(
        fleetctl(&["gpu", "--config", &config]).status.code(),
        Some(2)
    );
}

// On a Mac, `fleetctl gpu` reads the GPU through macmon instead; no
// test talks to hardware, so this runs elsewhere only.
#[cfg(not(target_os = "macos"))]
#[test]
fn gpu_says_when_a_node_has_no_telemetry() {
    let dir = scratch("gpu");
    let config = node_config(
        &dir,
        Some("[gpu]\nnvidia_smi = \"/nonexistent/nvidia-smi\"\n"),
    );
    let out = fleetctl(&["gpu", "--config", &config]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("no GPU telemetry on this node"), "{text}");
    let json = fleetctl(&["gpu", "--config", &config, "--format", "json"]);
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json");
    assert!(
        value["unavailable"].is_string() && value["gpus"].as_array().is_some_and(Vec::is_empty)
    );
}
