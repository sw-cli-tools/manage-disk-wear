//! The steps of an update. Each runs its program with an explicit
//! argument list and returns what it found, or why it stopped.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Run `program` with `args` in `dir`; its output, or the first
/// line of what it said when it failed.
pub fn run(program: &Path, args: &[&str], dir: &Path) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", program.display()))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let said = said
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_string();
        return Err(format!(
            "{} {} failed: {said}",
            program.display(),
            args.join(" ")
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Refuse when tracked files have uncommitted changes: a pull could
/// fail half way, and the build would not be of a commit.
/// Untracked files (scratch, state) do not count.
pub fn clean_tree(git: &Path, repo: &Path) -> Result<(), String> {
    let changed = run(
        git,
        &["status", "--porcelain", "--untracked-files=no"],
        repo,
    )?;
    match changed.lines().next() {
        None => Ok(()),
        Some(first) => Err(format!(
            "the checkout has uncommitted changes to tracked files ({})",
            first.trim()
        )),
    }
}

/// Pull, as a fast-forward only. Returns the commit before and
/// after, short form.
pub fn pull(git: &Path, repo: &Path) -> Result<(String, String), String> {
    let before = run(git, &["rev-parse", "--short", "HEAD"], repo)?;
    run(git, &["pull", "--ff-only", "-q"], repo)
        .map_err(|e| format!("the pull is not a fast-forward, or failed: {e}"))?;
    let after = run(git, &["rev-parse", "--short", "HEAD"], repo)?;
    Ok((before, after))
}

/// Build the release `fleetctl` of the fleet-node component; the
/// path of the binary it made.
pub fn build(cargo: &Path, repo: &Path) -> Result<PathBuf, String> {
    let manifest = repo.join("components/fleet-node/Cargo.toml");
    let manifest = manifest.to_str().ok_or("the checkout path is not UTF-8")?;
    run(
        cargo,
        &["build", "--release", "-q", "--manifest-path", manifest],
        repo,
    )
    .map_err(|e| format!("the build failed: {e}"))?;
    let binary = repo.join("target/release/fleetctl");
    match binary.is_file() {
        true => Ok(binary),
        false => Err(format!("the build made no {}", binary.display())),
    }
}

/// Copy `binary` into `install/<version>/fleetctl` (a directory
/// that already holds it is left alone), then point `current` at it
/// through a new link renamed over the old one, which is atomic.
pub fn stage(binary: &Path, install: &Path, version: &str) -> Result<(), String> {
    let dir = install.join(version);
    let target = dir.join("fleetctl");
    if !target.is_file() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        let part = dir.join("fleetctl.part");
        std::fs::copy(binary, &part).map_err(|e| format!("cannot copy the build: {e}"))?;
        std::fs::rename(&part, &target).map_err(|e| format!("cannot place the build: {e}"))?;
    }
    let link = install.join("current.new");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(version, &link)
        .map_err(|e| format!("cannot link {version}: {e}"))?;
    std::fs::rename(&link, install.join("current")).map_err(|e| format!("cannot swap current: {e}"))
}
