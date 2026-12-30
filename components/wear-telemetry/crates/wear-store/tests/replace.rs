//! Store files stay readable whoever writes them: a snapshot is
//! taken as root, and the node manager reads it as another user.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use wear_store::index::{Entry, record};
use wear_store::sample::Sample;
use wear_store::series::append;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wear-store-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

fn mode(path: &Path) -> u32 {
    let meta = std::fs::metadata(path).expect("file exists");
    meta.permissions().mode() & 0o777
}

/// A private staging file stands in for a private umask, which
/// is per process and would reach the other tests.
fn private_staging(path: &Path) {
    let staged = path.with_extension("tmp");
    std::fs::write(&staged, "").expect("written");
    std::fs::set_permissions(&staged, PermissionsExt::from_mode(0o600)).expect("mode set");
}

#[test]
fn a_series_is_readable_by_everyone() {
    let path = tmp("mode-series").join("beast48-SERTEST.toml");
    private_staging(&path);
    let stamp = "2026-12-29T14:51:00-08:00";
    let sample = Sample::new(stamp, "beast48", "/dev/sda").expect("valid");
    append(&path, &sample).expect("appended");
    assert_eq!(mode(&path), 0o644);
}

#[test]
fn the_index_is_readable_by_everyone() {
    let dir = tmp("mode-index");
    let path = dir.join("index.toml");
    private_staging(&path);
    let entry = Entry {
        key: "beast48-SERTEST".to_string(),
        latest: "2026-12-29T14:51:00-08:00".to_string(),
        count: 1,
    };
    record(&dir, entry).expect("recorded");
    assert_eq!(mode(&path), 0o644);
}
