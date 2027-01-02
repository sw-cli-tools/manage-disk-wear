//! The free-space history file and the daily points drawn from
//! it. Each test has its own directory.

use std::path::PathBuf;

use catalog_types::{FileSystem, TrendPoint};
use node_facts::history::{attach, daily, read, record};

const GIB: u64 = 1024 * 1024 * 1024;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space-history-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    dir.join("state").join("space-history.toml")
}

fn fs(mount: &str, free_gib: u64) -> FileSystem {
    FileSystem {
        mount_point: mount.to_string(),
        device: "/dev/x".to_string(),
        fs_type: None,
        size_bytes: 500 * GIB,
        used_bytes: (500 - free_gib) * GIB,
        free_bytes: free_gib * GIB,
        free_history: Vec::new(),
        label: None,
    }
}

#[test]
fn readings_are_kept_hourly_at_most_and_dropped_after_the_window() {
    let path = scratch("hourly");
    assert_eq!(read(&path), Ok(Vec::new()), "no file yet is no readings");
    record(
        &path,
        &[fs("/", 300), fs("/data", 90)],
        "2026-09-01T08:00:00-07:00",
    )
    .expect("first");
    // Twenty minutes later: nothing new. A new mount is added.
    record(
        &path,
        &[fs("/", 299), fs("/new", 5)],
        "2026-09-01T08:20:00-07:00",
    )
    .expect("second");
    record(&path, &[fs("/", 250)], "2026-09-01T09:00:00-07:00").expect("an hour on");
    let seen = |path: &PathBuf| -> Vec<(String, u64)> {
        let all = read(path).expect("reads");
        all.iter()
            .map(|r| (r.mount.clone(), r.free_bytes / GIB))
            .collect()
    };
    assert_eq!(
        seen(&path),
        [
            ("/".to_string(), 300),
            ("/data".to_string(), 90),
            ("/new".to_string(), 5),
            ("/".to_string(), 250)
        ]
    );
    // 91 days after the first readings they are gone; later ones stay.
    record(&path, &[fs("/", 200)], "2026-12-01T08:30:00-08:00").expect("later");
    assert_eq!(seen(&path), [("/".to_string(), 200)]);
    assert!(
        !path.with_extension("toml.tmp").exists(),
        "replaced by rename"
    );
    std::fs::remove_dir_all(path.parent().and_then(|p| p.parent()).expect("dir")).ok();
}

#[test]
fn a_damaged_history_is_an_error_not_a_loss() {
    let path = scratch("damaged");
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(&path, "[[reading]]\nat = 5\n").expect("written");
    let why = record(&path, &[fs("/", 1)], "2026-12-01T08:30:00-08:00").expect_err("refused");
    assert!(why.contains("cannot parse space history"), "{why}");
    assert_eq!(
        std::fs::read_to_string(&path).expect("still there"),
        "[[reading]]\nat = 5\n"
    );
    assert!(
        record(&path, &[], "yesterday").is_err(),
        "a time that is not one"
    );
    std::fs::remove_dir_all(path.parent().and_then(|p| p.parent()).expect("dir")).ok();
}

#[test]
fn each_file_system_gets_one_point_a_day_in_gib() {
    let path = scratch("attach");
    for (day, hour, free) in [(1, 8, 300), (1, 20, 280), (2, 8, 270), (4, 8, 310)] {
        let now = format!("2026-12-0{day}T{hour:02}:00:00-08:00");
        record(&path, &[fs("/", free), fs("/data", 90)], &now).expect("recorded");
    }
    let mut systems = vec![fs("/", 310), fs("/data", 90), fs("/other", 1)];
    attach(&path, &mut systems).expect("attached");
    let values = |fs: &FileSystem| fs.free_history.iter().map(|p| p.value).collect::<Vec<_>>();
    assert_eq!(
        values(&systems[0]),
        [280.0, 270.0, 310.0],
        "the last reading of each day"
    );
    assert_eq!(systems[0].free_history[0].at, "2026-12-01T20:00:00-08:00");
    assert_eq!(values(&systems[1]).len(), 3);
    assert!(systems[2].free_history.is_empty());
    std::fs::remove_dir_all(path.parent().and_then(|p| p.parent()).expect("dir")).ok();
}

#[test]
fn daily_points_are_sorted_windowed_and_skip_unreadable_times() {
    let point = |at: &str, value: f64| TrendPoint {
        at: at.to_string(),
        value,
    };
    let points = vec![
        point("2026-12-10T08:00:00Z", 3.0),
        point("2026-01-01T08:00:00Z", 1.0),
        point("not a time", 9.0),
        point("2026-12-09T08:00:00Z", 2.0),
        point("2026-12-10T06:00:00Z", 2.5),
    ];
    let kept: Vec<f64> = daily(points).iter().map(|p| p.value).collect();
    assert_eq!(
        kept,
        [2.0, 3.0],
        "older than 90 days before the newest is left out"
    );
    assert!(daily(Vec::new()).is_empty());
}
