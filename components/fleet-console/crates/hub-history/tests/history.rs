//! The history recorder: few points, right points, small file.

use std::path::PathBuf;

use catalog_types::NodeView;
use hub_history::Recorder;
use hub_history::query::{full_in_days, slope_per_day};

const GIB: u64 = 1 << 30;
const DAY: i64 = 86_400;
const T0: i64 = 1_800_000_000;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hub-history-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp");
    dir.join("history.sqlite3")
}

/// A node view with the given free space on /data, build output,
/// memory in use and bytes written.
fn view(online: bool, free: u64, build: u64, used_mem: u64, written_tb: f64) -> NodeView {
    serde_json::from_value(serde_json::json!({
        "name": "beast48", "url": "https://beast48:7600", "online": online,
        "facts": {
            "node": "beast48",
            "host": { "os": "linux", "arch": "x86_64", "memory_bytes": 64 * GIB,
                      "memory_available_bytes": 64 * GIB - used_mem,
                      "swap_total_bytes": 8 * GIB, "swap_used_bytes": 0, "load": [1.5, 1.0, 0.5] },
            "filesystems": [
                { "mount_point": "/data", "device": "/dev/sda1", "fs_type": "ext4",
                  "size_bytes": 1000 * GIB, "used_bytes": 1000 * GIB - free, "free_bytes": free },
                { "mount_point": "/dev/shm", "device": "tmpfs", "fs_type": "tmpfs",
                  "size_bytes": 32 * GIB, "used_bytes": 0, "free_bytes": 32 * GIB }
            ],
            "drives": [ { "device": "/dev/nvme0n1", "collected_at": "2027-01-01T00:00:00Z", "samples": 1,
                          "wear_pct": 3.0, "written_tb": written_tb, "power_on_hours": 1000 } ]
        },
        "report": { "node": "beast48", "generated_at": "2027-01-01T00:00:00Z", "placements": [
            { "project": "p", "node": "beast48", "path": "/data/p",
              "usage": { "total_bytes": build, "source_bytes": 0, "git_bytes": 0, "build_bytes": build } }
        ] }
    }))
    .expect("view")
}

fn points(rec: &Recorder, metric: &str) -> Vec<(i64, i64)> {
    rec.history(metric, None, 0)
        .expect("history")
        .into_iter()
        .flat_map(|s| s.points)
        .collect()
}

#[test]
fn an_unchanged_value_writes_nothing_and_a_moved_one_writes_once() {
    let rec = Recorder::open(&tmp("steps")).expect("open");
    let first = rec
        .record(&view(true, 500 * GIB, 10 * GIB, 8 * GIB, 1.0), T0)
        .expect("record");
    assert!(first > 5, "first sight writes each series: {first}");
    // A minute later, nothing moved by its threshold.
    let same = rec
        .record(
            &view(true, 500 * GIB - (GIB / 2), 10 * GIB, 9 * GIB, 1.005),
            T0 + 60,
        )
        .expect("record");
    assert_eq!(same, 0);
    let moved = rec
        .record(&view(true, 498 * GIB, 10 * GIB, 9 * GIB, 1.005), T0 + 120)
        .expect("record");
    assert_eq!(moved, 1, "only free space moved");
    assert_eq!(
        points(&rec, "free_space"),
        [(T0, 500 * 1024), (T0 + 120, 498 * 1024)]
    );
    // Memory-backed file systems are not tracked.
    assert!(
        rec.history("free_space", None, 0)
            .expect("h")
            .iter()
            .all(|s| s.subject == "/data")
    );
}

#[test]
fn an_offline_node_records_only_that_it_went_offline() {
    let rec = Recorder::open(&tmp("offline")).expect("open");
    rec.record(&view(true, 500 * GIB, 10 * GIB, 8 * GIB, 1.0), T0)
        .expect("record");
    let off = rec
        .record(&view(false, 100 * GIB, 0, 0, 0.0), T0 + 60)
        .expect("record");
    assert_eq!(off, 1);
    assert_eq!(
        rec.record(&view(false, 100 * GIB, 0, 0, 0.0), T0 + 120)
            .expect("record"),
        0
    );
    assert_eq!(points(&rec, "online"), [(T0, 1), (T0 + 60, 0)]);
    assert_eq!(points(&rec, "free_space"), [(T0, 500 * 1024)]);
}

#[test]
fn noisy_values_become_one_daily_maximum_and_mean() {
    let rec = Recorder::open(&tmp("daily")).expect("open");
    let day0 = T0.div_euclid(DAY) * DAY;
    // A busy day and an idle night, every ten minutes: nothing written.
    for i in 0..144 {
        let used = if i % 144 < 72 { 40 * GIB } else { 4 * GIB };
        rec.record(&view(true, 500 * GIB, 10 * GIB, used, 1.0), day0 + i * 600)
            .expect("record");
    }
    assert!(points(&rec, "memory_used").is_empty());
    rec.record(&view(true, 500 * GIB, 10 * GIB, 4 * GIB, 1.0), day0 + DAY)
        .expect("record");
    let found = rec.history("memory_used", None, 0).expect("history");
    let by = |m: &str| {
        found
            .iter()
            .find(|s| s.metric == m)
            .map(|s| s.points.clone())
            .expect(m)
    };
    assert_eq!(by("memory_used.max"), [(day0 + DAY / 2, 40 * 1024)]);
    assert_eq!(by("memory_used.mean"), [(day0 + DAY / 2, 22 * 1024)]);
    // The same daily cycle again moves neither summary.
    for i in 0..144 {
        let used = if i < 72 { 40 * GIB } else { 4 * GIB };
        rec.record(
            &view(true, 500 * GIB, 10 * GIB, used, 1.0),
            day0 + DAY + i * 600,
        )
        .expect("record");
    }
    rec.record(
        &view(true, 500 * GIB, 10 * GIB, 4 * GIB, 1.0),
        day0 + 2 * DAY,
    )
    .expect("record");
    assert_eq!(
        rec.history("memory_used", None, 0)
            .expect("h")
            .iter()
            .map(|s| s.points.len())
            .sum::<usize>(),
        2
    );
}

#[test]
fn a_busy_week_stays_within_a_few_kilobytes_a_day() {
    let path = tmp("week");
    let rec = Recorder::open(&path).expect("open");
    // Polled every minute for a week: building fills 30 GiB a day,
    // a cleanup frees it each night, the drive writes 80 GB a day,
    // and memory swings between busy and idle.
    let (mut free, mut written) = (500 * GIB, 10.0);
    for i in 0..7 * 1440 {
        let minute = i % 1440;
        if minute < 720 {
            free -= 30 * GIB / 720;
        } else if minute == 1439 {
            free = 500 * GIB;
        }
        written += 0.080 / 1440.0;
        let used = if minute < 720 { 40 * GIB } else { 4 * GIB };
        rec.record(
            &view(true, free, 10 * GIB + (500 * GIB - free), used, written),
            T0 + i * 60,
        )
        .expect("record");
    }
    drop(rec);
    let size = std::fs::metadata(&path).expect("file").len();
    eprintln!("a busy week: {size} bytes");
    assert!(size <= 64 * 1024, "a week took {size} bytes");
}

#[test]
fn a_series_that_writes_too_much_has_its_threshold_doubled() {
    let rec = Recorder::open(&tmp("burst")).expect("open");
    // Free space swinging by 1.5 GiB every minute: past the 1 GiB
    // step, not past the doubled one.
    for i in 0..200 {
        let free = if i % 2 == 0 {
            500 * GIB
        } else {
            498 * GIB + GIB / 2
        };
        rec.record(&view(true, free, 10 * GIB, 8 * GIB, 1.0), T0 + i * 60)
            .expect("record");
    }
    let n = points(&rec, "free_space").len();
    assert!((51..=60).contains(&n), "stopped soon after the burst: {n}");
}

#[test]
fn falling_free_space_forecasts_when_the_disk_fills() {
    // 100 GiB free, falling 10 GiB a day.
    let pts: Vec<_> = (0..10)
        .map(|d| (T0 + d * DAY, (100 - 10 * d) * 1024))
        .collect();
    let now = T0 + 9 * DAY;
    let slope = slope_per_day(&pts, now).expect("slope");
    assert!((slope + 10.0 * 1024.0).abs() < 1.0, "{slope}");
    let days = full_in_days(&pts, now).expect("falling");
    assert!((days - 1.0).abs() < 0.01, "{days}");
    assert_eq!(full_in_days(&[(T0, 5), (T0 + DAY, 9)], T0 + DAY), None);
}

#[test]
fn a_graph_carries_capacity_forecast_and_rate() {
    let rec = Recorder::open(&tmp("graph")).expect("open");
    for d in 0..10 {
        let free = (100 - 10 * d as u64) * GIB;
        rec.record(
            &view(true, free, 10 * GIB, 8 * GIB, 1.0 + 0.05 * d as f64),
            T0 + d * DAY,
        )
        .expect("record");
    }
    let now = T0 + 9 * DAY;
    let free = rec
        .graph("free_space", Some("beast48"), 0, now)
        .expect("graph");
    assert_eq!(free.len(), 1);
    assert_eq!(free[0].total, Some(1000 * 1024));
    let days = free[0].full_in_days.expect("forecast");
    assert!((days - 1.0).abs() < 0.05, "{days}");
    let written = rec.graph("data_written", None, 0, now).expect("graph");
    let rate = written[0].per_day.expect("rate");
    assert!((rate - 50.0).abs() < 1.0, "GB a day: {rate}");
    assert!(
        rec.graph("free_space", Some("max"), 0, now)
            .expect("graph")
            .is_empty()
    );
}

#[test]
fn opening_makes_the_folder_the_file_goes_in() {
    let file = tmp("folder")
        .with_file_name("new")
        .join("deeper")
        .join("history.sqlite3");
    Recorder::open(&file).expect("open");
    assert!(file.exists());
}
