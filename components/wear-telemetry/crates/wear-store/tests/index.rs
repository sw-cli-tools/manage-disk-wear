//! Index tests: upsert semantics, multiple keys, missing file.

use std::path::PathBuf;

use wear_store::index::{self, Entry};
use wear_store::series::StoreError;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wear-index-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

fn entry(key: &str, latest: &str, count: u64) -> Entry {
    Entry {
        key: key.to_owned(),
        latest: latest.to_owned(),
        count,
    }
}

#[test]
fn load_on_missing_index_is_empty() {
    let rows = index::load(&tmp("missing")).expect("load ok");
    assert!(rows.is_empty());
}

#[test]
fn record_upserts_by_key() {
    let dir = tmp("upsert");
    index::record(&dir, entry("large12-SER1", "2026-12-20T14:00:00-08:00", 1)).expect("record ok");
    index::record(&dir, entry("large12-SER1", "2026-12-21T09:00:00-08:00", 4)).expect("record ok");
    index::record(&dir, entry("large12-SER2", "2026-12-21T10:00:00-08:00", 2)).expect("record ok");
    let mut rows = index::load(&dir).expect("load ok");
    rows.sort_by(|a, b| a.key.cmp(&b.key));
    assert_eq!(rows.len(), 2, "one row per key, no duplicates");
    assert_eq!(rows[0].key, "large12-SER1");
    assert_eq!(rows[0].count, 4, "count updated");
    assert_eq!(rows[0].latest, "2026-12-21T09:00:00-08:00");
    assert_eq!(rows[1].key, "large12-SER2");
}

#[test]
fn index_survives_reopen() {
    let dir = tmp("reopen");
    index::record(&dir, entry("h-s", "2026-12-20T14:00:00-08:00", 7)).expect("record ok");
    let rows = index::load(&dir).expect("load ok");
    assert_eq!(rows, vec![entry("h-s", "2026-12-20T14:00:00-08:00", 7)]);
}

#[test]
fn corrupt_index_is_a_typed_error() {
    let dir = tmp("corrupt");
    std::fs::write(dir.join("index.toml"), "not [ valid toml").expect("write");
    let err = index::load(&dir).expect_err("corrupt index");
    assert!(matches!(err, StoreError::Parse { .. }), "got {err}");
}
