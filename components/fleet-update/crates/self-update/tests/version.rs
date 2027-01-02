//! Which build runs, and how two builds' commits relate, over git
//! repositories the tests create.

use std::path::{Path, PathBuf};
use std::process::Command;

use self_update::version::{Relation, code_changed, commit_of, named, relate};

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

fn commit(dir: &Path, name: &str) -> String {
    std::fs::write(dir.join(name), name).expect("file");
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", name]);
    git(dir, &["rev-parse", "--short", "HEAD"])
}

#[test]
fn a_staged_build_is_named_by_its_directory() {
    let exe = PathBuf::from("/home/u/.local/fleetctl/0.1.0-85a0369/fleetctl");
    assert_eq!(named(&exe).as_deref(), Some("0.1.0-85a0369"));
    assert_eq!(commit_of("0.1.0-85a0369"), Some("85a0369"));
    // A cargo build run in place is no staged build.
    assert_eq!(named(Path::new("/repo/target/release/fleetctl")), None);
    assert_eq!(commit_of("0.1.0-old"), None);
}

#[test]
fn commits_relate_by_ancestry_in_the_checkout() {
    let dir = std::env::temp_dir().join(format!("self-update-relate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    git(&dir, &["init", "-q"]);
    let one = commit(&dir, "one");
    let two = commit(&dir, "two");
    git(&dir, &["checkout", "-q", "-b", "side", &one]);
    let side = commit(&dir, "side");
    let git = Path::new("git");
    assert_eq!(relate(git, &dir, &two, &two), Relation::Same);
    assert_eq!(relate(git, &dir, &one, &two), Relation::Older);
    assert_eq!(relate(git, &dir, &two, &one), Relation::Newer);
    assert_eq!(relate(git, &dir, &side, &two), Relation::Diverged);
    assert_eq!(relate(git, &dir, "1234567", &two), Relation::Unknown);
}

#[test]
fn only_changes_under_components_or_cargo_count_as_code() {
    let dir = std::env::temp_dir().join(format!("self-update-code-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("components")).expect("dir");
    std::fs::create_dir_all(dir.join("docs")).expect("dir");
    git(&dir, &["init", "-q"]);
    let one = commit(&dir, "components/a.rs");
    let docs = commit(&dir, "docs/b.md");
    let code = commit(&dir, "components/c.rs");
    let git = Path::new("git");
    assert!(!code_changed(git, &dir, &one, &docs));
    assert!(code_changed(git, &dir, &docs, &code));
    // When git cannot tell, it counts as changed: build to be safe.
    assert!(code_changed(git, &dir, "1234567", &code));
}
