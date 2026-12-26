//! `fleetctl projects` end to end over a repository the test
//! creates, plus the binary's exit codes. `git` must be on PATH.

use std::path::{Path, PathBuf};
use std::process::Command;

use catalog_types::NodeReport;
use fleetctl::cli::Sort;
use fleetctl::projects::{problems, report};

/// A unique scratch directory per test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleetctl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir.canonicalize().expect("scratch dir resolves")
}

/// A node config scanning `<dir>/roots`, with one repository in it.
fn node(dir: &Path, extra_root: &str) -> PathBuf {
    let repo = dir.join("roots/proj");
    std::fs::create_dir_all(&repo).expect("repo dir");
    let ok = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["init", "-q", "-b", "main"])
        .status()
        .expect("git runs")
        .success();
    assert!(ok, "git init");
    let config = dir.join("node.toml");
    let text = format!(
        "[node]\nname = \"testnode\"\n[scan]\nroots = [\"{}\"{extra_root}]\n",
        dir.join("roots").display()
    );
    std::fs::write(&config, text).expect("config written");
    config
}

fn fleetctl(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fleetctl"))
        .args(args)
        .output()
        .expect("fleetctl runs")
}

#[test]
fn report_lists_the_repository() {
    let dir = scratch("report");
    let report = report(&node(&dir, ""), Path::new("git"), Sort::Path).expect("config loads");
    assert_eq!(report.node, "testnode");
    assert_eq!(report.placements.len(), 1);
    assert_eq!(report.placements[0].project, "local/proj");
    assert!(problems(&report).is_empty());
}

#[test]
fn problems_name_the_root_and_the_placement() {
    let dir = scratch("problems");
    let config = node(&dir, ", \"/nonexistent/root\"");
    let report = report(&config, Path::new("/nonexistent/git"), Sort::Path).expect("config loads");
    let problems = problems(&report);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("/nonexistent/root"), "{problems:?}");
    assert!(problems[1].contains("roots/proj"), "{problems:?}");
}

#[test]
fn clean_scan_exits_zero_and_prints_parseable_toml() {
    let dir = scratch("exit0");
    let config = node(&dir, "");
    let out = fleetctl(&[
        "projects",
        "--config",
        &config.to_string_lossy(),
        "--format",
        "toml",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let report: NodeReport =
        toml::from_str(&String::from_utf8_lossy(&out.stdout)).expect("stdout is TOML");
    assert_eq!(report.placements.len(), 1);
    assert!(out.stderr.is_empty());
}

#[test]
fn problems_exit_one_with_reasons_on_stderr() {
    let dir = scratch("exit1");
    let config = node(&dir, ", \"/nonexistent/root\"");
    let out = fleetctl(&["projects", "--config", &config.to_string_lossy()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("fleetctl: cannot read /nonexistent/root"),
        "{stderr}"
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("local/proj"));
}

#[test]
fn bad_config_exits_two() {
    let out = fleetctl(&["projects", "--config", "/nonexistent/node.toml"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("fleetctl: cannot read /nonexistent/node.toml"),
        "{stderr}"
    );
}

#[test]
fn version_block_and_help_notes_are_present() {
    let version = fleetctl(&["--version"]);
    let text = String::from_utf8_lossy(&version.stdout).into_owned();
    for want in [
        "Copyright (c) 2026 Michael A Wright",
        "License: MIT",
        "Build Information:",
    ] {
        assert!(text.contains(want), "{want} missing from: {text}");
    }
    let help = fleetctl(&["--help"]);
    let text = String::from_utf8_lossy(&help.stdout).into_owned();
    assert!(text.contains("AI CODING AGENT INSTRUCTIONS:"), "{text}");
}

#[test]
fn sort_by_build_puts_the_largest_build_output_first() {
    let dir = scratch("sort");
    let config = node(&dir, "");
    for (name, bytes) in [("small", 10_000), ("big", 900_000), ("none", 0)] {
        let repo = dir.join("roots").join(name);
        std::fs::create_dir_all(repo.join(".git")).expect("fake checkout");
        if bytes > 0 {
            let deps = repo.join("target/debug/deps");
            std::fs::create_dir_all(&deps).expect("deps");
            std::fs::write(repo.join("target/CACHEDIR.TAG"), "").expect("tag");
            std::fs::write(deps.join("blob"), vec![b'x'; bytes]).expect("blob");
        }
    }
    let order = |sort| {
        let report = report(&config, Path::new("git"), sort).expect("config loads");
        let names: Vec<_> = report
            .placements
            .iter()
            .map(|p| {
                p.path
                    .file_name()
                    .expect("name")
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names
    };
    assert_eq!(order(Sort::Path), ["big", "none", "proj", "small"]);
    assert_eq!(order(Sort::Build)[..2], ["big", "small"]);
    assert_eq!(order(Sort::Total)[0], "big");
}
