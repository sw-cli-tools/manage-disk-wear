//! Drive wear from a snapshot store the tests write, and the
//! whole-node collection on the machine running the tests.

use std::path::{Path, PathBuf};

use catalog_types::config::{NodeConfig, NodeSection, ScanConfig, WearSection};
use node_facts::collect;
use node_facts::drives::drive_wear;
use wear_store::sample::{AtaSample, NvmeSample, Sample};
use wear_store::series::append;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("node-facts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

fn nvme(host: &str, stamp: &str, pct: f64) -> Sample {
    let mut sample = Sample::new(stamp, host, "/dev/nvme0")
        .expect("valid")
        .serial_with("NV1")
        .model_with("NX-2TB")
        .temperature_with(41.0);
    sample.nvme = Some(NvmeSample {
        percentage_used: Some(pct),
        available_spare_pct: Some(100.0),
        available_spare_threshold_pct: Some(10.0),
        media_errors: Some(0),
        data_units_written_tb: Some(0.42),
    });
    sample
}

fn store(dir: &Path) {
    for (stamp, pct) in [
        ("2026-12-20T10:00:00-08:00", 1.0),
        ("2026-12-21T10:00:00-08:00", 2.0),
    ] {
        append(&dir.join("large12-NV1.toml"), &nvme("large12", stamp, pct)).expect("appended");
    }
    let mut ata = Sample::new("2026-12-21T10:00:00-08:00", "large12", "/dev/sda")
        .expect("valid")
        .serial_with("HD1");
    ata.ata = Some(AtaSample {
        health: Some("passed".to_string()),
        ..AtaSample::default()
    });
    append(&dir.join("large12-HD1.toml"), &ata).expect("appended");
    let other = nvme("beast48", "2026-12-21T10:00:00-08:00", 9.0);
    append(&dir.join("beast48-NV1.toml"), &other).expect("appended");
    std::fs::write(dir.join("index.toml"), "").expect("index");
    std::fs::write(dir.join("notes.txt"), "not a series").expect("notes");
}

fn config(wear: Option<PathBuf>) -> NodeConfig {
    NodeConfig {
        node: NodeSection {
            name: "large12".to_string(),
            role: Some("arch".to_string()),
        },
        scan: ScanConfig {
            roots: vec![],
            max_depth: 1,
            skip: vec![],
        },
        wear: wear.map(|snapshots| WearSection {
            snapshots,
            rate_window_days: None,
        }),
        serve: Default::default(),
        clean: Default::default(),
        hub: Default::default(),
        terminal: Default::default(),
        models: None,
        status: None,
        update: None,
    }
}

#[test]
fn latest_reading_per_drive_of_this_node_only() {
    let dir = tmp("drives");
    store(&dir);
    let (drives, problems) = drive_wear(&dir, "large12", 30.0);
    assert!(problems.is_empty(), "{problems:?}");
    let devices: Vec<_> = drives.iter().map(|d| d.device.as_str()).collect();
    assert_eq!(devices, ["/dev/nvme0", "/dev/sda"]);
    let nvme = &drives[0];
    assert_eq!(nvme.wear_pct, Some(2.0), "the newest sample");
    assert_eq!(nvme.samples, 2);
    assert_eq!(nvme.collected_at, "2026-12-21T10:00:00-08:00");
    assert_eq!(nvme.written_tb, Some(0.42));
    assert_eq!(nvme.health, None, "NVMe has no ATA verdict; not guessed");
    assert_eq!(nvme.media_errors, Some(0));
    // A day apart, 1% to 2%, no bytes written between: the rate
    // by writes is zero (the recent write rate times the wear
    // each terabyte has cost).
    assert_eq!(nvme.rate_days, Some(1.0));
    assert_eq!(nvme.rate_basis.as_deref(), Some("writes"));
    assert_eq!(nvme.wear_pct_per_month, Some(0.0));
    assert_eq!(nvme.written_tb_per_month, Some(0.0));
    let sata = &drives[1];
    assert_eq!(sata.wear_pct_per_month, None);
    assert!(
        sata.rate_unknown
            .as_deref()
            .is_some_and(|w| w.contains("has 1 over")),
        "one reading is no rate: {sata:?}"
    );
    assert_eq!(drives[1].health.as_deref(), Some("passed"));
    assert_eq!(
        drives[1].wear_pct, None,
        "ATA has no wear percent; not guessed"
    );
}

#[test]
fn bad_series_file_is_a_problem_and_the_rest_survive() {
    let dir = tmp("badseries");
    store(&dir);
    std::fs::write(dir.join("large12-BAD.toml"), "samples = 3").expect("written");
    let (drives, problems) = drive_wear(&dir, "large12", 30.0);
    assert_eq!(drives.len(), 2);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("large12-BAD.toml"), "{problems:?}");
}

#[test]
fn missing_store_is_the_same_as_an_empty_one() {
    let (drives, problems) = drive_wear(Path::new("/nonexistent/snapshots"), "large12", 30.0);
    assert!(drives.is_empty());
    assert!(
        problems.is_empty(),
        "no snapshots yet is not a problem: {problems:?}"
    );
    let (drives, problems) = drive_wear(&tmp("empty-store"), "large12", 30.0);
    assert!(drives.is_empty() && problems.is_empty());
}

#[test]
fn store_path_that_is_not_a_directory_is_a_problem() {
    let file = tmp("notdir").join("snapshots");
    std::fs::write(&file, "a file, not a directory").expect("written");
    let (drives, problems) = drive_wear(&file, "large12", 30.0);
    assert!(drives.is_empty());
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("cannot read wear snapshots"),
        "{problems:?}"
    );
}

#[test]
fn collect_reports_this_machine() {
    let dir = tmp("collect");
    store(&dir);
    let facts = collect(&config(Some(dir)), Path::new("df"));
    assert_eq!(facts.node, "large12");
    assert_eq!(facts.role.as_deref(), Some("arch"));
    assert_eq!(facts.host.os, std::env::consts::OS);
    assert!(facts.host.cpus.is_some_and(|n| n > 0));
    assert!(
        facts.filesystems.iter().any(|f| f.mount_point == "/"),
        "{facts:?}"
    );
    assert_eq!(facts.drives.len(), 2);
    assert!(facts.problems.is_empty(), "{:?}", facts.problems);
}

#[test]
fn no_wear_section_and_no_df_still_report() {
    let facts = collect(&config(None), Path::new("/nonexistent/df"));
    assert!(facts.drives.is_empty());
    assert!(facts.filesystems.is_empty());
    assert_eq!(facts.problems.len(), 1, "{:?}", facts.problems);
    assert!(facts.problems[0].contains("/nonexistent/df"));
}
