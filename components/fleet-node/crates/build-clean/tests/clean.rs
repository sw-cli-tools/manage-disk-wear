//! Cleanup over build trees the tests create, including one that
//! real `cargo` builds. Every test gets its own temp directory.

use std::path::{Path, PathBuf};
use std::process::Command;

use build_clean::{Level, apply, plan};
use fs2::FileExt;
use project_scan::usage::measure;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("build-clean-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir.canonicalize().expect("tmp dir resolves")
}

fn write(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().expect("has parent")).expect("dirs created");
    std::fs::write(path, vec![b'x'; bytes]).expect("file written");
}

/// A checkout with a hand-made Cargo target: two host profiles
/// and one cross profile.
fn fake(name: &str) -> PathBuf {
    let repo = tmp(name);
    let target = repo.join("target");
    write(&repo.join("src/main.rs"), 100);
    write(&target.join("CACHEDIR.TAG"), 10);
    write(&target.join("debug/.cargo-lock"), 0);
    write(&target.join("debug/deps/app-abc"), 300_000);
    write(&target.join("debug/deps/libdep-1.rlib"), 100_000);
    write(&target.join("debug/build/x/out"), 50_000);
    write(&target.join("debug/incremental/a/b.o"), 200_000);
    write(&target.join("debug/.fingerprint/f"), 10_000);
    write(&target.join("debug/app.d"), 5_000);
    std::fs::hard_link(target.join("debug/deps/app-abc"), target.join("debug/app")).expect("link");
    write(&target.join("release/deps/app-def"), 150_000);
    write(
        &target.join("wasm32-unknown-unknown/release/deps/app.wasm"),
        80_000,
    );
    repo
}

fn names(repo: &Path, paths: impl Iterator<Item = PathBuf>) -> Vec<String> {
    paths
        .map(|p| {
            p.strip_prefix(repo)
                .expect("inside repo")
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn planned(repo: &Path, level: Level) -> Vec<String> {
    let plan = plan(repo, level).expect("plans");
    names(repo, plan.items.into_iter().map(|i| i.path))
}

#[test]
fn each_level_lists_what_it_would_remove_and_changes_nothing() {
    let repo = fake("levels");
    let before = measure(&repo).expect("measured").0;
    assert_eq!(
        planned(&repo, Level::Incremental),
        ["target/debug/incremental"]
    );
    assert_eq!(
        planned(&repo, Level::KeepBinaries),
        [
            "target/debug/.fingerprint",
            "target/debug/app.d",
            "target/debug/build",
            "target/debug/deps",
            "target/debug/incremental",
            "target/release/deps",
            "target/wasm32-unknown-unknown/release/deps",
        ]
    );
    assert_eq!(
        planned(&repo, Level::Profile),
        [
            "target/debug",
            "target/release",
            "target/wasm32-unknown-unknown/release"
        ]
    );
    assert_eq!(planned(&repo, Level::Target), ["target"]);
    assert_eq!(
        measure(&repo).expect("measured").0,
        before,
        "planning only reads"
    );
}

#[test]
fn keep_binaries_does_not_count_data_the_kept_binary_still_holds() {
    let repo = fake("estimate");
    let plan = plan(&repo, Level::KeepBinaries).expect("plans");
    let deps = plan
        .items
        .iter()
        .find(|i| i.path.ends_with("debug/deps"))
        .expect("deps planned");
    // deps holds 400 kB, 300 kB of it shared with the kept binary.
    assert!((100_000..200_000).contains(&deps.bytes), "{}", deps.bytes);
    assert_eq!(
        plan.total_bytes,
        plan.items.iter().map(|i| i.bytes).sum::<u64>()
    );

    let before = measure(&repo).expect("measured").0.build_bytes;
    let outcome = apply(&plan, &repo.join("audit.toml"), "testnode");
    let after = measure(&repo).expect("measured").0.build_bytes;
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert_eq!(outcome.freed_bytes, plan.total_bytes);
    assert_eq!(
        before - after,
        outcome.freed_bytes,
        "the estimate is what was freed"
    );
    assert!(repo.join("target/debug/app").is_file(), "binary kept");
    assert!(!repo.join("target/debug/deps").exists());
}

#[test]
fn apply_removes_exactly_the_plan_and_logs_each_path() {
    let repo = fake("apply");
    let log = repo.join("state/audit.toml");
    let plan = plan(&repo, Level::Incremental).expect("plans");
    let outcome = apply(&plan, &log, "testnode");
    assert_eq!(
        names(&repo, outcome.removed.iter().map(|i| i.path.clone())),
        ["target/debug/incremental"]
    );
    assert!(
        repo.join("target/debug/deps/app-abc").is_file(),
        "the rest is untouched"
    );
    assert!(repo.join("src/main.rs").is_file());

    apply(
        &build_clean::plan(&repo, Level::Target).expect("plans"),
        &log,
        "testnode",
    );
    assert!(!repo.join("target").exists());
    let text = std::fs::read_to_string(&log).expect("log written");
    let parsed: toml::Table = toml::from_str(&text).expect("log is valid TOML");
    let entries = parsed["deletion"].as_array().expect("deletion tables");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["node"].as_str(), Some("testnode"));
    assert_eq!(entries[0]["level"].as_str(), Some("incremental"));
    assert_eq!(entries[1]["level"].as_str(), Some("target"));
    assert!(
        entries[1]["path"]
            .as_str()
            .expect("path")
            .ends_with("/target")
    );
    assert!(entries[1]["bytes"].as_integer().expect("bytes") > 0);
}

#[test]
fn nothing_is_removed_while_a_build_holds_the_lock() {
    let repo = fake("locked");
    let lock = std::fs::File::open(repo.join("target/debug/.cargo-lock")).expect("lock file");
    lock.lock_exclusive().expect("test holds the build lock");
    let plan = plan(&repo, Level::Target).expect("plans");
    assert_eq!(plan.blocked.len(), 1, "{:?}", plan.blocked);
    assert!(plan.blocked[0].contains("a build is running"));
    assert_eq!(plan.items.len(), 1, "a blocked plan is still listed");
    let outcome = apply(&plan, &repo.join("audit.toml"), "testnode");
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.problems.len(), 1);
    assert!(repo.join("target/debug/deps/app-abc").is_file());
    assert!(
        !repo.join("audit.toml").exists(),
        "nothing removed, nothing logged"
    );

    FileExt::unlock(&lock).expect("released");
    assert!(
        build_clean::plan(&repo, Level::Target)
            .expect("plans")
            .blocked
            .is_empty()
    );
}

#[test]
fn symlinks_are_neither_followed_nor_removed() {
    let repo = fake("symlink");
    let outside = tmp("symlink-outside");
    write(&outside.join("precious/data"), 1000);
    let incremental = repo.join("target/debug/incremental");
    std::fs::remove_dir_all(&incremental).expect("removed");
    std::os::unix::fs::symlink(outside.join("precious"), &incremental).expect("symlink");
    std::os::unix::fs::symlink(
        outside.join("precious"),
        repo.join("target/debug/deps/link"),
    )
    .expect("symlink");

    assert!(
        planned(&repo, Level::Incremental).is_empty(),
        "a symlinked dir is not planned"
    );
    let plan = plan(&repo, Level::Target).expect("plans");
    let outcome = apply(&plan, &repo.join("audit.toml"), "testnode");
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert!(!repo.join("target").exists());
    assert!(
        outside.join("precious/data").is_file(),
        "the link target survives"
    );
}

#[test]
fn a_tampered_plan_cannot_reach_outside_the_checkout() {
    let repo = fake("tamper");
    let outside = tmp("tamper-outside");
    write(&outside.join("keep"), 10);
    let mut plan = plan(&repo, Level::Incremental).expect("plans");
    plan.items[0].path = outside.clone();
    plan.items.push(build_clean::Item {
        path: repo.clone(),
        bytes: 0,
    });
    let outcome = apply(&plan, &repo.join("audit.toml"), "testnode");
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.problems.len(), 2, "{:?}", outcome.problems);
    assert!(outside.join("keep").is_file() && repo.join("src/main.rs").is_file());
}

#[test]
fn checkout_without_build_output_plans_nothing() {
    let repo = tmp("nobuild");
    write(&repo.join("src/main.rs"), 100);
    let plan = plan(&repo, Level::Target).expect("plans");
    assert!(plan.items.is_empty() && plan.blocked.is_empty());
    assert_eq!(plan.total_bytes, 0);
    assert!(build_clean::plan(Path::new("/nonexistent/checkout"), Level::Target).is_err());
}

/// A real Cargo build in progress blocks cleanup. The crate's
/// build script sleeps so the build is still running when the
/// plan is made.
#[test]
fn real_cargo_build_in_progress_blocks_cleanup() {
    let repo = tmp("realbusy");
    std::fs::create_dir_all(repo.join("src")).expect("src");
    std::fs::write(
        repo.join("Cargo.toml"),
        "[package]\nname = \"slow\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(repo.join("src/main.rs"), "fn main() {}\n").expect("main");
    std::fs::write(
        repo.join("build.rs"),
        "fn main() { std::thread::sleep(std::time::Duration::from_secs(6)); }\n",
    )
    .expect("build script");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let mut build = Command::new(&cargo)
        .args(["build", "--offline", "--quiet"])
        .current_dir(&repo)
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .spawn()
        .expect("cargo starts");
    // Wait until the build script is running: its own executable
    // exists only once Cargo has compiled it and holds the locks.
    let mut blocked = Vec::new();
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        blocked = plan(&repo, Level::Target)
            .map(|p| p.blocked)
            .unwrap_or_default();
        if !blocked.is_empty() {
            break;
        }
    }
    let finished = build.wait().expect("cargo finishes");
    assert!(finished.success());
    assert_eq!(blocked.len(), 1, "a running build must block cleanup");
    assert!(
        plan(&repo, Level::Target)
            .expect("plans")
            .blocked
            .is_empty(),
        "free once it ends"
    );
}

/// The claim behind the keep-binaries level, on a crate that real
/// Cargo builds: after cleaning, the executable still runs.
#[test]
fn real_cargo_binary_survives_keep_binaries() {
    let repo = tmp("real");
    std::fs::create_dir_all(repo.join("src")).expect("src");
    std::fs::write(
        repo.join("Cargo.toml"),
        "[package]\nname = \"keepme\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        repo.join("src/main.rs"),
        "fn main() { println!(\"still here\"); }\n",
    )
    .expect("main");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let built = Command::new(&cargo)
        .args(["build", "--offline", "--quiet"])
        .current_dir(&repo)
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .output()
        .expect("cargo runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let binary = repo.join("target/debug/keepme");
    assert!(
        binary.is_file(),
        "cargo placed the executable at the top of the profile"
    );

    let plan = plan(&repo, Level::KeepBinaries).expect("plans");
    assert!(plan.blocked.is_empty(), "{:?}", plan.blocked);
    let before = measure(&repo).expect("measured").0.build_bytes;
    let outcome = apply(&plan, &repo.join("audit.toml"), "testnode");
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    // Whatever layout this Cargo uses, only top-level files are
    // left in the profile: the executable and Cargo's lock files.
    let left: Vec<_> = std::fs::read_dir(repo.join("target/debug"))
        .expect("profile dir")
        .flatten()
        .collect();
    assert!(left.iter().all(|e| e.path().is_file()), "{left:?}");
    assert!(!repo.join("target/debug/keepme.d").exists());
    assert!(!outcome.removed.is_empty());
    let after = measure(&repo).expect("measured").0.build_bytes;
    assert!(after < before, "{after} < {before}");
    assert_eq!(before - after, outcome.freed_bytes);

    let ran = Command::new(&binary).output().expect("binary runs");
    assert!(ran.status.success());
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "still here\n");

    // And Cargo can build the profile again afterwards.
    let rebuilt = Command::new(&cargo)
        .args(["build", "--offline", "--quiet"])
        .current_dir(&repo)
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .status()
        .expect("cargo runs");
    assert!(rebuilt.success());
}
