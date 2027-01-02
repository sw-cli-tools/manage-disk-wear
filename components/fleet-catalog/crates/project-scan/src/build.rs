//! Recognize Cargo build output. A target directory is any
//! directory Cargo has marked (`CACHEDIR.TAG` or
//! `.rustc_info.json`), whatever it is called and wherever it
//! sits in the checkout; a profile directory is one holding
//! Cargo's per-profile state. Two layouts exist: older Cargo
//! keeps `deps/` and `.fingerprint/` in the profile directory,
//! newer Cargo keeps everything under `build/<package>/<hash>/`.
//! Both write a `.cargo-lock` file there.

use std::path::{Path, PathBuf};

/// One profile directory inside a target directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Absolute path of the profile directory.
    pub path: PathBuf,
    /// Its directory name (`debug`, `release`, ...).
    pub profile: String,
    /// Target triple for `<target>/<triple>/<profile>` layouts.
    pub triple: Option<String>,
}

/// Whether `dir` is a Cargo target directory.
pub fn is_cargo_target(dir: &Path) -> bool {
    dir.join("CACHEDIR.TAG").is_file() || dir.join(".rustc_info.json").is_file()
}

/// Profile directories of a target directory, sorted by path:
/// `<target>/<profile>` and `<target>/<triple>/<profile>`.
pub fn profiles(target: &Path) -> Vec<Profile> {
    let mut found = Vec::new();
    for (path, name) in subdirs(target) {
        if is_profile(&path) {
            found.push(Profile {
                path,
                profile: name,
                triple: None,
            });
            continue;
        }
        for (inner, profile) in subdirs(&path) {
            if is_profile(&inner) {
                found.push(Profile {
                    path: inner,
                    profile,
                    triple: Some(name.clone()),
                });
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// Whether `dir` holds Cargo's per-profile build state.
fn is_profile(dir: &Path) -> bool {
    dir.join(".cargo-lock").is_file()
        || ["deps", ".fingerprint", "build"]
            .iter()
            .any(|name| dir.join(name).is_dir())
}

/// Real subdirectories of `dir` (symlinks excluded) with names.
fn subdirs(dir: &Path) -> Vec<(PathBuf, String)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.path(), e.file_name().to_string_lossy().into_owned()))
        .collect()
}
