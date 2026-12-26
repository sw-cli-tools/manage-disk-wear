//! Git facts of one checkout, from the `git` program run with
//! explicit argument arrays. `--no-optional-locks` keeps `git
//! status` from rewriting the index: a scan must not write.

use std::path::Path;
use std::process::Command;

use catalog_types::GitState;

/// Read the git state of `repo` using the `git` binary at `git`.
pub fn git_state(git: &Path, repo: &Path) -> Result<GitState, String> {
    let status = run(git, repo, &["status", "--porcelain=v2", "--branch"])?;
    let mut state = parse_status(&status);
    // Both of these fail in ordinary situations (no origin, no
    // commits yet); that is "unknown", not an error.
    state.remote = run(git, repo, &["config", "--get", "remote.origin.url"]).ok();
    state.last_commit = run(git, repo, &["log", "-1", "--format=%cI"]).ok();
    Ok(state)
}

/// Parse `git status --porcelain=v2 --branch` output.
pub fn parse_status(text: &str) -> GitState {
    let mut state = GitState::default();
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            state.branch = (head != "(detached)").then(|| head.to_string());
        } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
            let mut parts = ab.split_whitespace();
            state.ahead = parts.next().and_then(|a| a.strip_prefix('+')?.parse().ok());
            state.behind = parts.next().and_then(|b| b.strip_prefix('-')?.parse().ok());
        } else if !line.starts_with('#') && !line.is_empty() {
            state.dirty = true;
        }
    }
    state
}

/// Run one git command in `repo`; trimmed stdout, or the reason
/// it failed (including an empty answer).
fn run(git: &Path, repo: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new(git)
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", git.display()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {}: {}", args[0], stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.is_empty() && args[0] != "status" {
        return Err(format!("git {}: no output", args[0]));
    }
    Ok(stdout)
}
