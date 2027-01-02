//! End-to-end scan tests over repositories the tests create.
//! Every test gets its own temp directory; `git` must be on PATH.

use std::path::{Path, PathBuf};
use std::process::Command;

use catalog_types::config::{NodeConfig, NodeSection, ScanConfig};
use project_scan::discover::discover;
use project_scan::scan;
use project_scan::usage::measure;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("project-scan-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir.canonicalize().expect("tmp dir resolves")
}

fn git(repo: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs")
        .status
        .success();
    assert!(ok, "git {args:?} in {}", repo.display());
}

fn write(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().expect("has parent")).expect("dirs created");
    std::fs::write(path, vec![b'x'; bytes]).expect("file written");
}

fn repo(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    std::fs::create_dir_all(&path).expect("repo dir created");
    git(&path, &["init", "-q", "-b", "main"]);
    write(&path.join("src/lib.rs"), 100);
    git(&path, &["add", "."]);
    git(&path, &["commit", "-q", "-m", "first"]);
    path
}

fn config(root: &Path) -> NodeConfig {
    NodeConfig {
        node: NodeSection {
            name: "testnode".to_string(),
            role: None,
        },
        scan: ScanConfig {
            roots: vec![root.to_path_buf()],
            max_depth: 3,
            skip: vec!["target".to_string()],
        },
        wear: None,
        serve: Default::default(),
        clean: Default::default(),
        hub: Default::default(),
        terminal: Default::default(),
        models: None,
        status: None,
        update: None,
    }
}

#[test]
fn discovers_repositories_and_stops_inside_them() {
    let root = tmp("discover");
    let a = repo(&root, "a");
    let b = repo(&root, "group/b");
    repo(&a, "vendored/inner");
    repo(&root, ".hidden/c");
    repo(&root, "target/d");
    repo(&root, "one/two/three/four/too-deep");
    std::os::unix::fs::symlink(&a, root.join("link-to-a")).expect("symlink");
    let (found, problems) = discover(&config(&root).scan);
    assert_eq!(found, [a, b]);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn missing_root_is_a_problem_not_a_failure() {
    let root = tmp("missing");
    let mut cfg = config(&root);
    cfg.scan.roots.push(root.join("nope"));
    let (placements, problems) = scan(&cfg, Path::new("git"));
    assert!(placements.is_empty());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("nope"), "{problems:?}");
}

#[test]
fn placement_reports_git_state_and_project_id() {
    let root = tmp("gitstate");
    let path = repo(&root, "proj");
    git(
        &path,
        &["remote", "add", "origin", "git@github.com:Owner/Proj.git"],
    );
    let (placements, _) = scan(&config(&root), Path::new("git"));
    assert_eq!(placements.len(), 1);
    let p = &placements[0];
    assert_eq!(p.project, "github.com/owner/proj");
    assert_eq!(p.node, "testnode");
    assert_eq!(p.path, path);
    let state = p.git.as_ref().expect("git state");
    assert_eq!(state.branch.as_deref(), Some("main"));
    assert!(!state.dirty);
    assert!(state.last_commit.is_some());
    assert!(p.errors.is_empty(), "{:?}", p.errors);

    write(&path.join("untracked.txt"), 1);
    let (placements, _) = scan(&config(&root), Path::new("git"));
    assert!(placements[0].git.as_ref().expect("git state").dirty);
}

#[test]
fn repository_without_origin_or_commits_is_still_listed() {
    let root = tmp("bare-bones");
    let path = root.join("fresh");
    std::fs::create_dir_all(&path).expect("dir");
    git(&path, &["init", "-q", "-b", "main"]);
    let (placements, _) = scan(&config(&root), Path::new("git"));
    let p = &placements[0];
    assert_eq!(p.project, "local/fresh");
    let state = p.git.as_ref().expect("git state");
    assert_eq!(
        (state.remote.as_ref(), state.last_commit.as_ref()),
        (None, None)
    );
}

#[test]
fn missing_git_binary_is_a_row_error() {
    let root = tmp("nogit");
    repo(&root, "proj");
    let (placements, _) = scan(&config(&root), Path::new("/nonexistent/git"));
    let p = &placements[0];
    assert!(p.git.is_none());
    assert!(p.usage.is_some(), "usage does not need git");
    assert_eq!(p.errors.len(), 1, "{:?}", p.errors);
}

#[test]
fn scanning_does_not_touch_the_index() {
    let root = tmp("readonly");
    let path = repo(&root, "proj");
    let index = path.join(".git/index");
    let before = std::fs::metadata(&index)
        .expect("index")
        .modified()
        .expect("mtime");
    // A touched file makes a plain `git status` refresh the index.
    write(&path.join("src/lib.rs"), 100);
    scan(&config(&root), Path::new("git"));
    let after = std::fs::metadata(&index)
        .expect("index")
        .modified()
        .expect("mtime");
    assert_eq!(before, after);
}

#[test]
fn usage_splits_source_git_and_build_output() {
    let root = tmp("usage");
    let path = repo(&root, "proj");
    let target = path.join("target");
    write(&target.join("CACHEDIR.TAG"), 10);
    write(&target.join("debug/deps/proj-abc"), 300_000);
    write(&target.join("debug/incremental/x/y.o"), 100_000);
    write(&target.join("release/.fingerprint/f"), 50_000);
    write(&target.join("aarch64-apple-darwin/release/deps/z"), 200_000);
    // The executable Cargo places beside deps/ is a hard link.
    std::fs::hard_link(
        target.join("debug/deps/proj-abc"),
        target.join("debug/proj"),
    )
    .expect("hard link");
    // A directory merely named target is source, not build output.
    write(&path.join("docs/target/notes.md"), 20_000);

    let (usage, dirs) = measure(&path).expect("measured");
    assert_eq!(
        usage.total_bytes,
        usage.source_bytes + usage.git_bytes + usage.build_bytes
    );
    assert!(usage.git_bytes > 0);
    assert!(usage.source_bytes >= 20_000, "{usage:?}");
    assert!((650_000..800_000).contains(&usage.build_bytes), "{usage:?}");

    let names: Vec<_> = dirs
        .iter()
        .map(|d| d.path.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "target/aarch64-apple-darwin/release",
            "target/debug",
            "target/release"
        ]
    );
    assert_eq!(dirs[0].triple.as_deref(), Some("aarch64-apple-darwin"));
    assert_eq!(dirs[1].profile, "debug");
    assert!(
        (400_000..500_000).contains(&dirs[1].bytes),
        "hard link counted once: {dirs:?}"
    );
}

#[test]
fn nested_workspace_target_is_found() {
    let root = tmp("nested");
    let path = repo(&root, "proj");
    let target = path.join("components/one/target");
    write(&target.join(".rustc_info.json"), 10);
    write(&target.join("debug/deps/a"), 40_000);
    let (_, dirs) = measure(&path).expect("measured");
    assert_eq!(dirs.len(), 1);
    assert_eq!(dirs[0].path, Path::new("components/one/target/debug"));
}

#[test]
fn unreadable_checkout_is_an_error_value() {
    let err = measure(Path::new("/nonexistent/checkout")).expect_err("must fail");
    assert!(err.contains("/nonexistent/checkout"), "{err}");
}

#[test]
fn placement_carries_saga_status_and_reports_a_bad_record() {
    let root = tmp("saga");
    let good = repo(&root, "good");
    std::fs::create_dir_all(good.join(".agentrail")).expect("dir");
    std::fs::write(
        good.join(".agentrail/saga.toml"),
        "name = \"s\"\nstatus = \"active\"\ncurrent_step = 2\n",
    )
    .expect("saga written");
    let bad = repo(&root, "bad");
    std::fs::create_dir_all(bad.join(".agentrail")).expect("dir");
    std::fs::write(bad.join(".agentrail/saga.toml"), "not toml at all [").expect("written");

    let (placements, _) = scan(&config(&root), Path::new("git"));
    assert_eq!(placements[0].path, bad);
    assert_eq!(placements[0].saga, None);
    assert_eq!(placements[0].errors.len(), 1, "{:?}", placements[0].errors);
    let saga = placements[1].saga.as_ref().expect("saga read");
    assert_eq!((saga.name.as_str(), saga.current_step), ("s", 2));
    assert!(placements[1].errors.is_empty());
}

#[test]
fn newer_cargo_layout_profiles_are_found() {
    // Newer Cargo has no deps/ or .fingerprint/ in the profile
    // directory: state lives under build/<package>/<hash>/.
    let root = tmp("newlayout");
    let path = repo(&root, "proj");
    let target = path.join("target");
    write(&target.join("CACHEDIR.TAG"), 10);
    write(&target.join("debug/.cargo-lock"), 0);
    write(&target.join("debug/build/proj/5a5f/out/proj"), 300_000);
    write(
        &target.join("release/build/proj/77aa/fingerprint/bin-proj"),
        1_000,
    );
    write(&target.join("doc/proj/index.html"), 1_000);
    let (_, dirs) = measure(&path).expect("measured");
    let names: Vec<_> = dirs
        .iter()
        .map(|d| d.path.to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["target/debug", "target/release"]);
}

#[test]
fn a_quick_scan_reads_git_but_measures_nothing() {
    let root = tmp("quick");
    let path = repo(&root, "proj");
    write(&path.join("big.bin"), 64 * 1024);
    let (placements, problems) = project_scan::scan::scan_quick(&config(&root), Path::new("git"));
    assert!(problems.is_empty(), "{problems:?}");
    let p = &placements[0];
    assert!(p.git.is_some());
    assert!(p.usage.is_none());
    assert!(p.build_dirs.is_empty());
    assert!(p.measuring, "sizes are still to be measured");
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let (full, _) = scan(&config(&root), Path::new("git"));
    assert!(!full[0].measuring);
    assert!(full[0].usage.is_some());
}

#[test]
fn sizes_from_an_earlier_scan_carry_over_until_measured_again() {
    let root = tmp("carry");
    repo(&root, "proj");
    let (full, _) = scan(&config(&root), Path::new("git"));
    let (mut quick, _) = project_scan::scan::scan_quick(&config(&root), Path::new("git"));
    project_scan::scan::carry_sizes(&mut quick, &full);
    assert_eq!(quick[0].usage, full[0].usage);
    assert_eq!(quick[0].build_dirs, full[0].build_dirs);
    assert!(quick[0].measuring, "carried sizes are not fresh");
    // A checkout the earlier scan did not have keeps no sizes.
    let (mut new, _) = project_scan::scan::scan_quick(&config(&root), Path::new("git"));
    project_scan::scan::carry_sizes(&mut new, &[]);
    assert!(new[0].usage.is_none());
}

#[test]
fn each_build_directory_says_when_it_was_last_built() {
    let root = tmp("built-at");
    let path = repo(&root, "proj");
    let target = path.join("target");
    write(&target.join("CACHEDIR.TAG"), 10);
    write(&target.join("debug/deps/proj-abc"), 1_000);
    write(&target.join("debug/proj"), 1_000);
    write(&target.join("release/deps/proj-def"), 1_000);
    // A build rewrites the binary beside deps/: its time is the build's.
    let binary = std::fs::File::options()
        .write(true)
        .open(target.join("debug/proj"))
        .expect("binary");
    let later = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_893_456_000); // 2030-01-01
    binary.set_modified(later).expect("set time");
    let (_, dirs) = measure(&path).expect("measured");
    let debug = dirs.iter().find(|d| d.profile == "debug").expect("debug");
    assert!(
        debug
            .built_at
            .as_deref()
            .is_some_and(|t| t.starts_with("2029-12-31") || t.starts_with("2030-01-01")),
        "{debug:?}"
    );
    let release = dirs
        .iter()
        .find(|d| d.profile == "release")
        .expect("release");
    let year = release.built_at.as_deref().expect("release built_at");
    assert!(year.starts_with("20") && year < "2030", "{release:?}");
}
