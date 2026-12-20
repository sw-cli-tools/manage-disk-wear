//! Series storage tests: appends, prune rules, locking under
//! concurrent writers. Every test gets its own temp directory.

use std::path::PathBuf;
use std::time::Duration;

use wear_store::config::PruneRules;
use wear_store::sample::Sample;
use wear_store::series::{StoreError, load, prune};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wear-store-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

fn rules(keep_last: u32, max_age_days: u32) -> PruneRules {
    PruneRules {
        keep_last,
        max_age_days,
    }
}

fn utc(days_ago: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now() - chrono::Duration::days(days_ago)
}

fn stamp(days_ago: i64) -> String {
    utc(days_ago).to_rfc3339()
}

fn sample(days_ago: i64, tag: &str) -> Sample {
    Sample::new(&stamp(days_ago), "large12", "/dev/sda")
        .expect("valid")
        .serial_with("SERTEST")
        .model_with(tag)
}

#[test]
fn append_creates_series_and_counts() {
    let dir = tmp("append");
    let path = dir.join("large12-SERTEST.toml");
    assert_eq!(load(&path).expect("load ok"), None, "missing file is None");
    let n1 = append_sample(&path, sample(3, "first"));
    let n2 = append_sample(&path, sample(1, "second"));
    assert_eq!((n1, n2), (1, 2));
    let series = load(&path).expect("load ok").expect("series exists");
    assert_eq!(series.host, "large12");
    assert_eq!(series.serial.as_deref(), Some("SERTEST"));
    assert_eq!(series.samples.len(), 2);
    assert_eq!(series.samples[0].model.as_deref(), Some("first"));
    assert_eq!(series.samples[1].model.as_deref(), Some("second"));
}

fn append_sample(path: &std::path::Path, s: Sample) -> usize {
    wear_store::series::append(path, &s).expect("append ok")
}

#[test]
fn prune_keeps_newest_two_and_respects_count() {
    let dir = tmp("prune-count");
    let path = dir.join("large12-SERTEST.toml");
    for days in [8, 6, 3, 1] {
        append_sample(&path, sample(days, &format!("d{days}")));
    }
    let (kept, removed) = prune(&path, &rules(2, 365), utc(0)).expect("prune ok");
    assert_eq!((kept, removed), (2, 2));
    let series = load(&path).expect("load ok").expect("exists");
    // The two most recent survive regardless of count.
    assert_eq!(series.samples[0].model.as_deref(), Some("d3"));
    assert_eq!(series.samples[1].model.as_deref(), Some("d1"));
}

#[test]
fn prune_keeps_recent_even_beyond_count_floor() {
    // keep_last larger than present samples: nothing removed.
    let dir = tmp("prune-room");
    let path = dir.join("large12-SERTEST.toml");
    for days in [5, 2] {
        append_sample(&path, sample(days, &format!("d{days}")));
    }
    let (kept, removed) = prune(&path, &rules(8, 365), utc(0)).expect("prune ok");
    assert_eq!((kept, removed), (2, 0));
}

#[test]
fn prune_drops_old_but_keeps_newest_two() {
    let dir = tmp("prune-age");
    let path = dir.join("large12-SERTEST.toml");
    for days in [400, 370, 10, 1] {
        append_sample(&path, sample(days, &format!("d{days}")));
    }
    let (kept, removed) = prune(&path, &rules(512, 365), utc(0)).expect("prune ok");
    assert_eq!((kept, removed), (2, 2));
    let series = load(&path).expect("load ok").expect("exists");
    assert_eq!(series.samples[0].model.as_deref(), Some("d10"));
    assert_eq!(series.samples[1].model.as_deref(), Some("d1"));
}

#[test]
fn prune_on_missing_series_is_noop() {
    let dir = tmp("prune-missing");
    let path = dir.join("large12-SERTEST.toml");
    let (kept, removed) = prune(&path, &rules(2, 365), utc(0)).expect("prune ok");
    assert_eq!((kept, removed), (0, 0));
}

#[test]
fn unparseable_timestamps_are_kept_not_silently_dropped() {
    let dir = tmp("prune-badts");
    let path = dir.join("large12-SERTEST.toml");
    append_sample(&path, sample(30, "good"));
    // Corrupt the stored timestamp directly, then land a normal
    // append after it.
    let mut series = load(&path).expect("load ok").expect("exists");
    series.samples[0].collected_at = "not-a-timestamp".to_owned();
    let text = toml::to_string_pretty(&series).expect("serializes");
    std::fs::write(&path, text).expect("direct write");
    append_sample(&path, sample(1, "new"));
    let (kept, _removed) = prune(&path, &rules(2, 365), utc(0)).expect("prune ok");
    assert_eq!(kept, 2, "bad-timestamp sample is kept, not dropped");
}

#[test]
fn concurrent_appends_serialize() {
    let dir = tmp("concurrent");
    let path = dir.join("large12-SERTEST.toml");
    let paths: Vec<std::path::PathBuf> = (0..4).map(|_| path.clone()).collect();
    let handles: Vec<_> = paths
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            std::thread::spawn(move || {
                // Stagger slightly so threads truly overlap.
                std::thread::sleep(Duration::from_millis(i as u64 * 5));
                wear_store::series::append(&p, &sample(i as i64, &format!("t{i}")))
                    .expect("concurrent append ok")
            })
        })
        .collect();
    let counts: Vec<usize> = handles
        .into_iter()
        .map(|h| h.join().expect("join"))
        .collect();
    assert!(
        counts.iter().all(|c| *c >= 1 && *c <= 4),
        "each append reported a sane count: {counts:?}"
    );
    let series = load(&path).expect("load ok").expect("exists");
    assert_eq!(series.samples.len(), 4, "no append lost: {counts:?}");
}

#[test]
fn bad_timestamp_is_a_typed_error() {
    let dir = tmp("badts");
    let path = dir.join("large12-SERTEST.toml");
    let bad = Sample {
        collected_at: "garbage".to_owned(),
        ..sample(0, "x")
    };
    let err = wear_store::series::append(&path, &bad).expect_err("bad stamp rejected");
    assert!(matches!(err, StoreError::BadTimestamp { .. }), "got {err}");
    // Nothing was written.
    assert_eq!(load(&path).expect("load ok"), None);
}

#[test]
fn tz_offset_is_preserved_in_storage() {
    // A +05:30 stamp round-trips with its offset intact.
    let s = Sample::new("2026-12-20T14:55:00+05:30", "large12", "/dev/sda").expect("valid");
    let dir = tmp("tz");
    let path = dir.join("large12-SERTEST.toml");
    wear_store::series::append(&path, &s).expect("append ok");
    let series = load(&path).expect("load ok").expect("exists");
    assert_eq!(series.samples[0].collected_at, "2026-12-20T14:55:00+05:30");
}
