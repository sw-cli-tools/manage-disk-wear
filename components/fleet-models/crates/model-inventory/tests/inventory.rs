//! The inventory over model trees the tests create. Every test
//! gets its own temp directory.

use std::path::{Path, PathBuf};

use model_inventory::config::{ModelsConfig, Root, Rule, load};
use model_inventory::{Kind, command, scan};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("model-inventory-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

fn write(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().expect("has parent")).expect("dirs created");
    std::fs::write(path, vec![b'x'; bytes]).expect("file written");
}

fn root(path: &Path, kind: Option<Kind>) -> Root {
    Root {
        path: path.to_path_buf(),
        kind,
        max_depth: 8,
    }
}

/// A tree with every recognized shape, and things that are not
/// models.
fn library(dir: &Path) {
    // Standalone weight files.
    write(&dir.join("llm/qwen4-coder-q5.gguf"), 9_000);
    write(&dir.join("llm/notes.txt"), 50);
    write(&dir.join("llm/data.bin"), 700);
    write(&dir.join("stt/ggml-large-v3.bin"), 3_000);
    // A model directory: one entry, all files counted.
    write(&dir.join("image/sdxl/model_index.json"), 10);
    write(
        &dir.join("image/sdxl/unet/diffusion_pytorch_model.safetensors"),
        5_000,
    );
    write(&dir.join("image/sdxl/vae/model.onnx"), 1_000);
    write(&dir.join("image/sdxl/README.md"), 90);
    // A tool's config.json with no weights is not a model, but
    // the weights below it still are.
    write(&dir.join("misc/config.json"), 20);
    write(&dir.join("misc/deep/voice.pth"), 400);
    // A Hugging Face hub cache entry: blobs are the data,
    // snapshots are symlinks to them.
    let hub = dir.join("hub/models--mlx-community--dora2-4bit");
    write(&hub.join("blobs/aaa"), 6_000);
    write(&hub.join("blobs/bbb"), 100);
    std::fs::create_dir_all(hub.join("snapshots/r1")).expect("snapshot dir");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(
            "../../blobs/aaa",
            hub.join("snapshots/r1/model.safetensors"),
        )
        .expect("link");
        std::os::unix::fs::symlink("../../blobs/bbb", hub.join("snapshots/r1/config.json"))
            .expect("link");
        // A symlink out of the tree is never followed.
        std::os::unix::fs::symlink("/", dir.join("llm/escape")).expect("link");
    }
}

#[test]
fn every_shape_of_model_is_listed_once_with_its_size_and_format() {
    let dir = tmp("shapes");
    library(&dir);
    let config = ModelsConfig {
        roots: vec![root(&dir, None)],
        ..Default::default()
    };
    let inventory = scan(&config);
    assert!(
        inventory.configured && inventory.problems.is_empty(),
        "{:?}",
        inventory.problems
    );
    let seen: Vec<(&str, &str, u64, u64)> = inventory
        .models
        .iter()
        .map(|m| (m.name.as_str(), m.format.as_str(), m.bytes, m.files))
        .collect();
    let mut expected = vec![
        ("qwen4-coder-q5.gguf", "gguf", 9_000, 1),
        ("sdxl", "onnx+safetensors", 6_100, 4),
        ("ggml-large-v3.bin", "ggml", 3_000, 1),
        ("voice.pth", "pytorch", 400, 1),
    ];
    #[cfg(unix)]
    expected.insert(1, ("mlx-community/dora2-4bit", "safetensors", 6_100, 2));
    #[cfg(not(unix))]
    expected.insert(2, ("mlx-community/dora2-4bit", "unknown", 6_100, 2));
    assert_eq!(
        seen, expected,
        "largest first; data.bin and notes.txt are not models"
    );
    assert_eq!(
        inventory.total_bytes,
        expected.iter().map(|e| e.2).sum::<u64>()
    );
    assert!(
        inventory.models.iter().all(|m| m.kind == Kind::Unknown),
        "no kind is guessed"
    );
    assert!(
        inventory
            .models
            .iter()
            .all(|m| m.modified.as_deref().is_some_and(|t| t.len() >= 20))
    );
    assert!(inventory.generated_at.is_some());
}

#[test]
fn kinds_come_only_from_the_configuration() {
    let dir = tmp("kinds");
    library(&dir);
    let config = ModelsConfig {
        roots: vec![
            root(&dir.join("llm"), Some(Kind::ChatLlm)),
            root(&dir.join("stt"), Some(Kind::SpeechToText)),
            root(&dir.join("misc"), None),
        ],
        rules: vec![
            Rule {
                contains: "CODER".to_string(),
                kind: Kind::CodingLlm,
            },
            Rule {
                contains: String::new(),
                kind: Kind::Tts,
            },
        ],
        ..Default::default()
    };
    let inventory = scan(&config);
    let kind = |name: &str| {
        inventory
            .models
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.kind)
    };
    assert_eq!(
        kind("qwen4-coder-q5.gguf"),
        Some(Kind::CodingLlm),
        "a rule wins over the root"
    );
    assert_eq!(
        kind("ggml-large-v3.bin"),
        Some(Kind::SpeechToText),
        "the root's kind"
    );
    assert_eq!(
        kind("voice.pth"),
        Some(Kind::Unknown),
        "an empty rule matches nothing"
    );
    assert_eq!(inventory.models.len(), 3);
}

#[test]
fn bad_roots_are_problems_and_depth_is_limited() {
    let dir = tmp("roots");
    library(&dir);
    let shallow = Root {
        max_depth: 0,
        ..root(&dir.join("misc"), None)
    };
    let config = ModelsConfig {
        roots: vec![
            root(&dir.join("missing"), None),
            root(&dir.join("llm/notes.txt"), None),
            shallow,
            root(&dir.join("llm"), None),
            root(&dir.join("llm"), None),
        ],
        ..Default::default()
    };
    let inventory = scan(&config);
    assert_eq!(inventory.problems.len(), 2, "{:?}", inventory.problems);
    assert!(
        inventory.problems[0].contains("missing")
            && inventory.problems[1].contains("not a directory")
    );
    let names: Vec<_> = inventory.models.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        ["qwen4-coder-q5.gguf"],
        "a root listed twice counts once; depth 0 stays out of misc/deep"
    );
    assert_eq!(inventory.total_bytes, 9_000);

    let empty = scan(&ModelsConfig::default());
    assert!(empty.models.is_empty() && empty.configured);
    assert!(command::table(&empty).contains("no models"));
}

#[test]
fn the_configuration_file_is_checked() {
    let dir = tmp("config");
    let file = dir.join("models.toml");
    std::fs::write(&file, "[[roots]]\npath = \"/disk2/models\"\nkind = \"coding-llm\"\n\n[[roots]]\npath = \"/disk2/tts\"\nmax_depth = 2\n\n[[rules]]\ncontains = \"whisper\"\nkind = \"speech-to-text\"\n\n[gpu]\nnvidia_smi = \"/usr/bin/nvidia-smi\"\n").expect("written");
    let config = load(&file).expect("loads");
    assert_eq!(config.roots[0].kind, Some(Kind::CodingLlm));
    assert_eq!(
        (
            config.roots[0].max_depth,
            config.roots[1].max_depth,
            config.roots[1].kind
        ),
        (8, 2, None)
    );
    assert_eq!(config.rules[0].kind, Kind::SpeechToText);
    assert_eq!(config.gpu.nvidia_smi, PathBuf::from("/usr/bin/nvidia-smi"));
    for bad in [
        "[[roots]]\npath = \"/x\"\nkind = \"llm\"\n",
        "[[roots]]\npath = \"/x\"\nkinds = \"tts\"\n",
        "roots = 3\n",
        "[[roots]]\n",
    ] {
        std::fs::write(&file, bad).expect("written");
        let why = load(&file).expect_err("refused");
        assert!(why.contains("models.toml"), "{why}");
    }
    assert!(load(&dir.join("absent.toml")).is_err());
    std::fs::write(&file, "").expect("written");
    assert_eq!(
        load(&file),
        Ok(ModelsConfig::default()),
        "an empty file is an empty configuration"
    );
}

#[test]
fn the_table_is_largest_first_with_a_total() {
    let dir = tmp("table");
    library(&dir);
    let inventory = scan(&ModelsConfig {
        roots: vec![
            root(&dir.join("llm"), Some(Kind::CodingLlm)),
            root(&dir.join("stt"), None),
        ],
        ..Default::default()
    });
    let table = command::table(&inventory);
    let lines: Vec<&str> = table.lines().collect();
    assert!(lines[0].trim_start().starts_with("SIZE"), "{table}");
    assert!(
        lines[1].contains("8.8 KiB")
            && lines[1].contains("gguf")
            && lines[1].contains("coding-llm"),
        "{table}"
    );
    assert!(
        lines[2].contains("ggml") && lines[2].contains("unknown"),
        "{table}"
    );
    assert!(
        lines[3].contains("11.7 KiB") && lines[3].contains("total in 2 models"),
        "{table}"
    );
    assert_eq!(command::human_bytes(512), "512 B");
}

#[test]
fn server_definitions_are_argument_arrays() {
    let dir = tmp("servers");
    let file = dir.join("models.toml");
    let text = "[[servers]]\nname = \"qwen4\"\nprogram = \"/usr/bin/llama-server\"\nargs = [\"-m\", \"/disk2/models/qwen4 coder.gguf\", \"--port\", \"8081\"]\nmodel = \"/disk2/models/qwen4 coder.gguf\"\nport = 8081\nhealth_url = \"http://127.0.0.1:8081/health\"\nexpected_memory_mib = 22000\n[servers.env]\nCUDA_VISIBLE_DEVICES = \"0\"\n\n[[servers]]\nname = \"dora2\"\nprogram = \"mlx_lm.server\"\n\n[control]\nremote = true\n";
    std::fs::write(&file, text).expect("written");
    let config = load(&file).expect("loads");
    let first = &config.servers[0];
    assert_eq!(
        first.args,
        ["-m", "/disk2/models/qwen4 coder.gguf", "--port", "8081"]
    );
    assert_eq!(
        (first.port, first.expected_memory_mib, first.start_secs),
        (Some(8081), Some(22000), 120)
    );
    assert_eq!(
        first.env.get("CUDA_VISIBLE_DEVICES").map(String::as_str),
        Some("0")
    );
    let second = &config.servers[1];
    assert!(second.args.is_empty() && second.port.is_none() && second.health_url.is_none());
    assert!(config.control.remote);
    assert!(!ModelsConfig::default().control.remote, "off unless set");
    // A shell string is not an argument array.
    for bad in [
        "[[servers]]\nname = \"x\"\nprogram = \"p\"\nargs = \"-m model\"\n",
        "[[servers]]\nname = \"x\"\ncommand = \"p -m model\"\n",
        "[[servers]]\nprogram = \"p\"\n",
    ] {
        std::fs::write(&file, bad).expect("written");
        assert!(load(&file).is_err(), "{bad}");
    }
}
