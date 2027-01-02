//! `fleetctl system`: the human form over a constructed report,
//! and the binary on the machine running the tests.

use std::process::Command;

use catalog_types::{DriveWear, FileSystem, HostFacts, NodeFacts};
use fleetctl::cli::Format;
use fleetctl::format::render;
use fleetctl::system::human;

fn facts() -> NodeFacts {
    NodeFacts {
        node: "large12".to_string(),
        role: Some("arch".to_string()),
        generated_at: None,
        problems: vec![],
        host: HostFacts {
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
            kernel: Some("Linux 6.12.1-arch1-1".to_string()),
            cpus: Some(24),
            memory_bytes: Some(256 * 1024 * 1024 * 1024),
            uptime_seconds: Some(3 * 86400 + 2 * 3600 + 5),
            ..HostFacts::default()
        },
        filesystems: vec![FileSystem {
            mount_point: "/home".to_string(),
            device: "/dev/nvme0n1p2".to_string(),
            fs_type: None,
            size_bytes: 2000 * 1024 * 1024 * 1024,
            used_bytes: 500 * 1024 * 1024 * 1024,
            free_bytes: 1500 * 1024 * 1024 * 1024,
            free_history: Vec::new(),
            label: Some("home-2024".to_string()),
        }],
        drives: vec![DriveWear {
            device: "/dev/nvme0".to_string(),
            model: Some("NX-2TB".to_string()),
            collected_at: "2026-12-21T10:00:00-08:00".to_string(),
            samples: 2,
            wear_pct: Some(2.0),
            spare_pct: Some(100.0),
            spare_threshold_pct: Some(10.0),
            written_tb: Some(0.4196),
            ..DriveWear::default()
        }],
    }
}

#[test]
fn human_form_shows_header_file_systems_and_drives() {
    let text = human(&facts());
    for want in [
        "large12 (arch): linux x86_64, kernel Linux 6.12.1-arch1-1, 24 CPUs, 256.0 GiB RAM, up 3d 2h",
        "FILE SYSTEMS",
        "/home  home-2024  /dev/nvme0n1p2  unknown",
        "/dev/nvme0  *no-label*  NX-2TB",
        "25%",
        "DRIVE WEAR",
        "2%",
        "100% (min 10%)",
        "0.42",
        "2026-12-21T10:00:00-08:00",
    ] {
        assert!(text.contains(want), "{want:?} missing from:\n{text}");
    }
    assert!(
        text.lines().all(|l| !l.ends_with(' ')),
        "no trailing spaces"
    );
}

#[test]
fn missing_values_say_unknown_or_na() {
    let mut facts = facts();
    facts.role = None;
    facts.host = HostFacts::default();
    facts.drives[0].wear_pct = None;
    let text = human(&facts);
    assert!(text.contains("(role unknown)"), "{text}");
    assert!(
        text.contains("kernel unknown, unknown CPUs, unknown RAM, up unknown"),
        "{text}"
    );
    assert!(text.contains("n/a"), "{text}");
    facts.drives.clear();
    assert!(human(&facts).contains("no stored wear snapshots for this node"));
}

#[test]
fn toml_and_json_round_trip() {
    let from_toml: NodeFacts =
        toml::from_str(&render(&facts(), Format::Toml, human)).expect("TOML parses");
    assert_eq!(from_toml, facts());
    let from_json: NodeFacts =
        serde_json::from_str(&render(&facts(), Format::Json, human)).expect("JSON parses");
    assert_eq!(from_json, facts());
}

#[test]
fn binary_reports_this_machine_and_only_flags_a_broken_store() {
    let dir = std::env::temp_dir().join(format!("fleetctl-system-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let config = dir.join("node.toml");
    let run = |text: &str| {
        std::fs::write(&config, text).expect("config written");
        Command::new(env!("CARGO_BIN_EXE_fleetctl"))
            .args(["system", "--format", "json", "--config"])
            .arg(&config)
            .output()
            .expect("fleetctl runs")
    };
    let out = run("[node]\nname = \"here\"\n[scan]\nroots = []\n");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let facts: NodeFacts = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(facts.node, "here");
    assert!(facts.filesystems.iter().any(|f| f.mount_point == "/"));

    // A snapshot directory that does not exist yet is not a problem.
    let wear = |store: &std::path::Path| {
        format!(
            "[node]\nname = \"here\"\n[scan]\nroots = []\n[wear]\nsnapshots = \"{}\"\n",
            store.display()
        )
    };
    let out = run(&wear(&dir.join("no-snapshots-yet")));
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty());
    let facts: NodeFacts = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert!(facts.problems.is_empty() && facts.drives.is_empty());

    // An unreadable series file is.
    let store = dir.join("snapshots");
    std::fs::create_dir_all(&store).expect("store dir");
    std::fs::write(store.join("here-BAD.toml"), "samples = 3").expect("bad series");
    let out = run(&wear(&store));
    assert_eq!(out.status.code(), Some(1));
    let facts: NodeFacts = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(facts.problems.len(), 1);
}
