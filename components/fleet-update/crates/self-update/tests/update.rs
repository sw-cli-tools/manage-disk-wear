//! Updates over git repositories the tests create; `git` must be on
//! PATH. No test builds anything: `cargo` is `true` or `false`, and
//! the "built" binary is a file the test writes.

use std::path::{Path, PathBuf};
use std::process::Command;

use self_update::job::update;
use self_update::types::{Outcome, Settings};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("self-update-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir");
    dir
}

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
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// An origin, the node's checkout of it, and an install directory
/// whose `current` points at an old build.
struct Fixture {
    origin: PathBuf,
    repo: PathBuf,
    install: PathBuf,
    root: PathBuf,
}

fn fixture(name: &str) -> Fixture {
    let root = tmp(name);
    let origin = root.join("origin.git");
    std::fs::create_dir_all(&origin).expect("origin dir");
    git(&origin, &["init", "--bare"]);
    let repo = root.join("repo");
    git(
        &root,
        &["clone", "-q", origin.to_str().expect("utf-8"), "repo"],
    );
    std::fs::write(repo.join(".gitignore"), "/target/\n").expect("ignore");
    std::fs::write(repo.join("a.txt"), "one\n").expect("file");
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "one"]);
    git(&repo, &["push", "-q", "origin", "HEAD:main"]);
    git(&repo, &["branch", "-q", "--set-upstream-to=origin/main"]);
    // What `cargo build` would leave behind.
    std::fs::create_dir_all(repo.join("target/release")).expect("target");
    std::fs::write(repo.join("target/release/fleetctl"), "new build").expect("binary");
    let install = root.join("install");
    std::fs::create_dir_all(install.join("0.1.0-old")).expect("old build dir");
    std::fs::write(install.join("0.1.0-old/fleetctl"), "old build").expect("old binary");
    std::os::unix::fs::symlink("0.1.0-old", install.join("current")).expect("current");
    Fixture {
        origin,
        repo,
        install,
        root,
    }
}

fn settings(f: &Fixture, cargo: &str) -> Settings {
    Settings {
        git: PathBuf::from("git"),
        cargo: PathBuf::from(cargo),
        repo: f.repo.clone(),
        install: f.install.clone(),
    }
}

/// Push a new commit to the origin from another clone.
fn upstream_commit(f: &Fixture) -> String {
    upstream_change(f, "components/b.txt")
}

/// Push a commit changing only `file` (relative) to the origin.
fn upstream_change(f: &Fixture, file: &str) -> String {
    let other = f.root.join("other");
    if !other.exists() {
        git(
            &f.root,
            &["clone", "-q", f.origin.to_str().expect("utf-8"), "other"],
        );
    }
    git(&other, &["pull", "-q"]);
    let path = other.join(file);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    std::fs::write(&path, format!("{stamp}\n")).expect("file");
    git(&other, &["add", "."]);
    git(&other, &["commit", "-qm", "two"]);
    git(&other, &["push", "-q", "origin", "HEAD:main"]);
    git(&other, &["rev-parse", "--short", "HEAD"])
}

fn current(f: &Fixture) -> String {
    std::fs::read_link(f.install.join("current"))
        .expect("link")
        .display()
        .to_string()
}

#[test]
fn a_new_commit_is_built_staged_and_made_current() {
    let f = fixture("new");
    let sha = upstream_commit(&f);
    let report = update(&settings(&f, "true"));
    assert_eq!(report.outcome, Outcome::Updated, "{report:?}");
    let version = format!("0.1.0-{sha}");
    assert_eq!(current(&f), version);
    assert_eq!(report.old.as_deref(), Some("0.1.0-old"));
    assert_eq!(report.new.as_deref(), Some(version.as_str()));
    let staged =
        std::fs::read_to_string(f.install.join(&version).join("fleetctl")).expect("staged");
    assert_eq!(staged, "new build");
    // The old build is left as it was: never overwrite a running binary.
    let old = std::fs::read_to_string(f.install.join("0.1.0-old/fleetctl")).expect("old");
    assert_eq!(old, "old build");
    assert!(!f.install.join("current.new").exists());
}

#[test]
fn running_the_latest_build_already_changes_nothing() {
    let f = fixture("current");
    upstream_commit(&f);
    assert_eq!(update(&settings(&f, "true")).outcome, Outcome::Updated);
    let before = current(&f);
    // A build would fail now: the second run must not build at all.
    let report = update(&settings(&f, "false"));
    assert_eq!(report.outcome, Outcome::Current, "{report:?}");
    assert_eq!(current(&f), before);
}

#[test]
fn uncommitted_changes_stop_it_before_the_pull() {
    let f = fixture("dirty");
    let sha_before = git(&f.repo, &["rev-parse", "--short", "HEAD"]);
    upstream_commit(&f);
    std::fs::write(f.repo.join("a.txt"), "edited\n").expect("edit");
    let report = update(&settings(&f, "true"));
    assert_eq!(report.outcome, Outcome::Failed);
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or("")
            .contains("uncommitted"),
        "{report:?}"
    );
    assert_eq!(git(&f.repo, &["rev-parse", "--short", "HEAD"]), sha_before);
    assert_eq!(current(&f), "0.1.0-old");
}

#[test]
fn a_pull_that_is_not_a_fast_forward_stops_it() {
    let f = fixture("diverged");
    upstream_commit(&f);
    std::fs::write(f.repo.join("c.txt"), "local\n").expect("file");
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-qm", "local"]);
    let report = update(&settings(&f, "true"));
    assert_eq!(report.outcome, Outcome::Failed, "{report:?}");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or("")
            .contains("fast-forward"),
        "{report:?}"
    );
    assert_eq!(current(&f), "0.1.0-old");
}

#[test]
fn a_failed_build_keeps_the_running_version() {
    let f = fixture("broken");
    upstream_commit(&f);
    let report = update(&settings(&f, "false"));
    assert_eq!(report.outcome, Outcome::Failed);
    assert!(
        report.error.as_deref().unwrap_or("").contains("build"),
        "{report:?}"
    );
    assert_eq!(current(&f), "0.1.0-old");
    assert!(!report.steps.is_empty());
}

#[test]
fn commits_that_change_no_code_need_no_build_or_restart() {
    let f = fixture("docs-only");
    upstream_commit(&f);
    assert_eq!(update(&settings(&f, "true")).outcome, Outcome::Updated);
    let before = current(&f);
    // Another node's config and a doc: nothing under components/.
    upstream_change(&f, "config/nodes/other.toml");
    upstream_change(&f, "docs/notes.md");
    // A build would fail: it must not run.
    let report = update(&settings(&f, "false"));
    assert_eq!(report.outcome, Outcome::Current, "{report:?}");
    assert!(
        report.steps.iter().any(|s| s.contains("no code changed")),
        "{report:?}"
    );
    assert_eq!(current(&f), before);
    // A code change after them is built.
    upstream_commit(&f);
    assert_eq!(update(&settings(&f, "true")).outcome, Outcome::Updated);
}
