//! The Cargo build locks. While it builds a profile, Cargo holds
//! locks on files in the profile directory: `.cargo-lock`, and in
//! newer versions also `.cargo-build-lock` and
//! `.cargo-artifact-lock`. Cleanup takes every one that exists
//! exclusively, so it cannot run under a build and a build cannot
//! start under it. (Seen with cargo 1.100: a running build holds
//! `.cargo-lock` shared and the other two exclusively.)

use std::fs::File;
use std::path::PathBuf;

use fs2::FileExt;

/// Lock file names Cargo uses in a profile directory.
pub const LOCK_FILES: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];

/// Take every lock that exists, or say which one is held. The
/// locks last while the returned files are alive. Opening a lock
/// file for reading does not write to it.
pub fn acquire(locks: &[PathBuf]) -> Result<Vec<File>, String> {
    let mut held = Vec::new();
    for path in locks {
        let Ok(file) = File::open(path) else {
            // No lock file: Cargo has never built this profile
            // here, or it was already cleaned.
            continue;
        };
        if file.try_lock_exclusive().is_err() {
            return Err(format!("a build is running: {} is locked", path.display()));
        }
        held.push(file);
    }
    Ok(held)
}

/// Why cleanup cannot run right now; empty when it can. The locks
/// are released again at once.
pub fn held(locks: &[PathBuf]) -> Vec<String> {
    acquire(locks).err().into_iter().collect()
}
