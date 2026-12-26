//! `fleetctl clean` through the built binary: a dry run by
//! default, deletion only with a matching --confirm, and only
//! for checkouts under the scan roots.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A scratch directory holding `roots/app` (a checkout with a
/// hand-made Cargo target), an `elsewhere/app` outside the roots,
/// and a node config whose audit log is in the scratch directory.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleetctl-clean-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for repo in ["roots/app", "elsewhere/app"] {
        let deps = dir.join(repo).join("target/debug/deps");
        std::fs::create_dir_all(&deps).expect("deps");
        std::fs::create_dir_all(dir.join(repo).join(".git")).expect("fake checkout");
        std::fs::create_dir_all(dir.join(repo).join("target/debug/incremental/x")).expect("incr");
        std::fs::write(dir.join(repo).join("target/CACHEDIR.TAG"), "").expect("tag");
        std::fs::write(deps.join("app-abc"), vec![b'x'; 200_000]).expect("blob");
        std::fs::write(
            dir.join(repo).join("target/debug/incremental/x/o"),
            vec![b'x'; 50_000],
        )
        .expect("incremental blob");
        std::fs::hard_link(
            deps.join("app-abc"),
            dir.join(repo).join("target/debug/app"),
        )
        .expect("binary link");
    }
    let dir = dir.canonicalize().expect("scratch resolves");
    let text = format!(
        "[node]\nname = \"testnode\"\n[scan]\nroots = [\"{}\"]\n[clean]\naudit_log = \"{}\"\n",
        dir.join("roots").display(),
        dir.join("state/audit.toml").display()
    );
    std::fs::write(dir.join("node.toml"), text).expect("config written");
    dir
}

fn clean(dir: &Path, checkout: &str, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fleetctl"))
        .arg("clean")
        .arg(dir.join(checkout))
        .arg("--config")
        .arg(dir.join("node.toml"))
        .args(extra)
        .output()
        .expect("fleetctl runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn default_is_a_dry_run_that_lists_paths_and_deletes_nothing() {
    let dir = scratch("dryrun");
    let out = clean(&dir, "roots/app", &["--level", "keep-binaries"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    for want in [
        "DRY RUN: nothing deleted.",
        "roots/app/target/debug/deps",
        "roots/app/target/debug/incremental",
        "total would free",
        "the next build here writes this much back",
        "--confirm app",
    ] {
        assert!(stdout.contains(want), "{want:?} missing from:\n{stdout}");
    }
    assert!(dir.join("roots/app/target/debug/deps/app-abc").is_file());
    assert!(
        !dir.join("state/audit.toml").exists(),
        "a dry run logs nothing"
    );
}

#[test]
fn confirm_must_name_the_checkout() {
    let dir = scratch("wrongname");
    let out = clean(
        &dir,
        "roots/app",
        &["--level", "target", "--confirm", "apq"],
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(text(&out.stderr).contains("nothing deleted (expected --confirm app)"));
    assert!(dir.join("roots/app/target").is_dir());
}

#[test]
fn confirmed_keep_binaries_deletes_logs_and_keeps_the_binary() {
    let dir = scratch("confirmed");
    let args = [
        "--level",
        "keep-binaries",
        "--confirm",
        "app",
        "--format",
        "toml",
    ];
    let out = clean(&dir, "roots/app", &args);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let outcome: build_clean::Outcome = toml::from_str(&text(&out.stdout)).expect("TOML outcome");
    assert_eq!(outcome.removed.len(), 2);
    assert!(outcome.freed_bytes >= 50_000 && outcome.problems.is_empty());
    assert!(
        dir.join("roots/app/target/debug/app").is_file(),
        "binary kept"
    );
    assert!(!dir.join("roots/app/target/debug/deps").exists());
    let log = std::fs::read_to_string(dir.join("state/audit.toml")).expect("audit log");
    let parsed: toml::Table = toml::from_str(&log).expect("valid TOML");
    assert_eq!(parsed["deletion"].as_array().expect("entries").len(), 2);

    // Nothing left at that level: still exit 0, and it says so.
    let again = clean(&dir, "roots/app", &["--level", "keep-binaries"]);
    assert_eq!(again.status.code(), Some(0));
    assert!(text(&again.stdout).contains("nothing to remove at this level"));
}

#[test]
fn checkouts_outside_the_scan_roots_are_refused() {
    let dir = scratch("outside");
    for checkout in ["elsewhere/app", "roots", "roots/app/target", "no/such/path"] {
        let out = clean(&dir, checkout, &["--level", "target", "--confirm", "app"]);
        assert_eq!(out.status.code(), Some(2), "{checkout}");
        assert!(out.stdout.is_empty(), "{checkout}");
    }
    assert!(
        dir.join("elsewhere/app/target/debug/deps/app-abc")
            .is_file()
    );
    assert!(dir.join("roots/app/target/debug/deps/app-abc").is_file());
}

#[test]
fn level_is_required_and_bad_config_exits_two() {
    let dir = scratch("args");
    let out = clean(&dir, "roots/app", &[]);
    assert_eq!(out.status.code(), Some(2), "clap usage error");
    let out = Command::new(env!("CARGO_BIN_EXE_fleetctl"))
        .args([
            "clean",
            "x",
            "--level",
            "target",
            "--config",
            "/nonexistent/node.toml",
        ])
        .output()
        .expect("fleetctl runs");
    assert_eq!(out.status.code(), Some(2));
}
