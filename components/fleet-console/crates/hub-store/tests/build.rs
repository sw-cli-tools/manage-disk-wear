//! The hub judges each node's build against its own, by ancestry
//! in a checkout the test creates.

use std::path::{Path, PathBuf};
use std::process::Command;

use catalog_types::{FleetView, HostFacts, Level, NodeFacts, NodeView};
use hub_store::status::{HubBuild, build, fleet_status};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A checkout with two commits; their short ids, oldest first.
fn checkout(name: &str) -> (PathBuf, String, String) {
    let dir = std::env::temp_dir().join(format!("hub-store-build-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    git(&dir, &["init", "-q"]);
    let mut ids = Vec::new();
    for file in ["one", "two"] {
        std::fs::write(dir.join(file), file).expect("file");
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-qm", file]);
        ids.push(git(&dir, &["rev-parse", "--short", "HEAD"]));
    }
    (dir, ids[0].clone(), ids[1].clone())
}

fn node(build: Option<String>) -> NodeView {
    NodeView {
        name: "beast48".to_string(),
        url: "https://beast48:7600".to_string(),
        online: true,
        last_seen: Some("2026-12-30T10:00:00-07:00".to_string()),
        error: None,
        report: None,
        facts: Some(NodeFacts {
            node: "beast48".to_string(),
            role: None,
            generated_at: None,
            problems: vec![],
            host: HostFacts {
                build,
                ..HostFacts::default()
            },
            filesystems: vec![],
            drives: vec![],
        }),
        sessions: None,
        status: None,
    }
}

fn hub(repo: &Path, commit: &str) -> HubBuild {
    HubBuild {
        build: format!("0.1.0-{commit}"),
        git: PathBuf::from("git"),
        repo: repo.to_path_buf(),
    }
}

#[test]
fn a_node_behind_the_hub_needs_an_update() {
    let (repo, one, two) = checkout("behind");
    let made = build(&node(Some(format!("0.1.0-{one}"))), &hub(&repo, &two));
    assert_eq!(made.level, Level::Red);
    assert!(made.text.contains("node update needed"), "{}", made.text);
    assert!(made.text.contains(&one), "{}", made.text);
}

#[test]
fn a_node_ahead_of_the_hub_means_the_hub_needs_one() {
    let (repo, one, two) = checkout("ahead");
    let made = build(&node(Some(format!("0.1.0-{two}"))), &hub(&repo, &one));
    assert_eq!(made.level, Level::Red);
    assert!(made.text.contains("hub update needed"), "{}", made.text);
    // A commit the hub's checkout has never fetched: the hub is behind too.
    let made = build(&node(Some("0.1.0-abcdef1".to_string())), &hub(&repo, &two));
    assert_eq!(made.level, Level::Red);
    assert!(made.text.contains("hub update needed"), "{}", made.text);
}

#[test]
fn the_same_build_is_green_and_an_unknown_one_gray() {
    let (repo, _, two) = checkout("same");
    let made = build(&node(Some(format!("0.1.0-{two}"))), &hub(&repo, &two));
    assert_eq!(made.level, Level::Green, "{}", made.text);
    assert!(made.text.contains(&two));
    assert_eq!(build(&node(None), &hub(&repo, &two)).level, Level::Gray);
}

#[test]
fn the_build_line_counts_in_the_fleet_status() {
    let (repo, one, two) = checkout("fleet");
    let view = FleetView {
        hub: "max".to_string(),
        generated_at: String::new(),
        nodes: vec![node(Some(format!("0.1.0-{one}")))],
    };
    let rules = node_status::rules::load(None).expect("defaults");
    let now = "2026-12-30T10:00:30-07:00";
    let status = fleet_status(&view, &rules, now, Some(&hub(&repo, &two)));
    assert_eq!(status.nodes[0].worst, Level::Red);
    assert_eq!(status.red, 1);
    assert!(status.nodes[0].build.is_some());
    // Without the hub's own build there is nothing to compare.
    let status = fleet_status(&view, &rules, now, None);
    assert!(status.nodes[0].build.is_none());
    assert_eq!(status.red, 0);
}
