//! Which build of fleetctl is running, and how the commits of two
//! builds relate. A staged build is named `<version>-<commit>` by
//! its directory (`0.1.0-85a0369/fleetctl`), so the name says what
//! it was built from.

use std::path::Path;
use std::process::{Command, Stdio};

/// The compatibility number of this code. Bump it by hand, and only
/// when every node must catch up: a route or a field that the hub
/// (or another node) now depends on. A commit that does not bump it
/// leaves every node compatible, so no node is told to update.
/// See docs/fleet-setup.md, "Compatibility number".
pub const COMPAT: u32 = 1;

/// What counts as code: a commit touching nothing here needs no
/// build (config, docs and step records do not).
const CODE: [&str; 2] = ["components", ".cargo"];

/// The running build's name, when it runs from a staged directory;
/// `None` for a build run in place (`target/release/fleetctl`).
pub fn running() -> Option<String> {
    let exe = std::fs::canonicalize(std::env::current_exe().ok()?).ok()?;
    named(&exe)
}

/// The build name of the binary at `exe`: its directory's name, if
/// that ends in a commit.
pub fn named(exe: &Path) -> Option<String> {
    let dir = exe.parent()?.file_name()?.to_str()?;
    commit_of(dir).map(|_| dir.to_string())
}

/// The commit a build name ends in (`0.1.0-85a0369` gives `85a0369`).
pub fn commit_of(build: &str) -> Option<&str> {
    let (_, commit) = build.rsplit_once('-')?;
    let hex = commit.len() >= 7 && commit.chars().all(|c| c.is_ascii_hexdigit());
    hex.then_some(commit)
}

/// Whether anything that is built changed between commits `from`
/// and `to`. When git cannot tell, it counts as changed.
pub fn code_changed(git: &Path, repo: &Path, from: &str, to: &str) -> bool {
    let status = Command::new(git)
        .args(["diff", "--quiet", from, to, "--"])
        .args(CODE)
        .current_dir(repo)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    !matches!(status.map(|s| s.code()), Ok(Some(0)))
}

/// How a node's commit stands to the hub's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// The same commit.
    Same,
    /// The node's is an ancestor of the hub's: the node is behind.
    Older,
    /// The hub's is an ancestor of the node's: the hub is behind.
    Newer,
    /// Neither contains the other (different branches).
    Diverged,
    /// The checkout does not have the node's commit, or git failed.
    Unknown,
}

/// How commit `node` stands to commit `hub` in the checkout `repo`.
pub fn relate(git: &Path, repo: &Path, node: &str, hub: &str) -> Relation {
    let quiet = |args: &[&str]| {
        Command::new(git)
            .args(args)
            .current_dir(repo)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()
    };
    let full = |c: &str| {
        let out = quiet(&["rev-parse", "--verify", "-q", &format!("{c}^{{commit}}")])?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let ancestor =
        |a: &str, b: &str| quiet(&["merge-base", "--is-ancestor", a, b]).map(|o| o.status.code());
    let (Some(node), Some(hub)) = (full(node), full(hub)) else {
        return Relation::Unknown;
    };
    if node == hub {
        return Relation::Same;
    }
    match (ancestor(&node, &hub), ancestor(&hub, &node)) {
        (Some(Some(0)), _) => Relation::Older,
        (_, Some(Some(0))) => Relation::Newer,
        (Some(Some(1)), Some(Some(1))) => Relation::Diverged,
        _ => Relation::Unknown,
    }
}
