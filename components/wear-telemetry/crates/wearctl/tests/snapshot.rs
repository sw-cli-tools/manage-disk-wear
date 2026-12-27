//! `wearctl snapshot` end to end with a stub smartctl that
//! replays fixtures. No hardware.

use std::path::{Path, PathBuf};

use wear_store::series::load;
use wearctl::snapshot::snapshot;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wearctl-snap-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// A stub smartctl: an NVMe drive at /dev/nvme0, a hard disk at
/// /dev/sda, a SATA SSD at /dev/sdb; anything else fails to open.
fn stub(dir: &Path) -> PathBuf {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../smart-probe/fixtures");
    let script = dir.join("smartctl");
    let body = format!(
        "#!/bin/sh\nfor a in \"$@\"; do case \"$a\" in\n\
         /dev/nvme0) cat '{0}/nvme.json'; exit 0;;\n\
         /dev/sda) cat '{0}/spinning-hd.json'; exit 0;;\n\
         /dev/sdb) cat '{0}/sata-ssd.json'; exit 0;;\nesac; done\nexit 2\n",
        fixtures.display()
    );
    std::fs::write(&script, body).expect("stub written");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    script
}

fn config(dir: &Path, devices: &str) -> PathBuf {
    let path = dir.join("fleet.toml");
    let body = format!("[host]\nname = \"large12\"\nrole = \"arch\"\n{devices}");
    std::fs::write(&path, body).expect("config written");
    path
}

fn only_series(store: &Path, device: &str) -> wear_store::series::Series {
    let files = std::fs::read_dir(store)
        .expect("store")
        .flatten()
        .map(|e| e.path());
    let all = files.filter_map(|p| load(&p).ok().flatten());
    let mut found: Vec<_> = all.filter(|s| s.device == device).collect();
    assert_eq!(found.len(), 1, "one series for {device}");
    found.remove(0)
}

#[test]
fn each_drive_gets_a_reading_with_its_kind_hours_and_configured_date() {
    let dir = scratch("kinds");
    let store = dir.join("snapshots");
    let cfg = config(
        &dir,
        "[[devices]]\npath = \"/dev/nvme0\"\n\
         [[devices]]\npath = \"/dev/sda\"\nmanufactured = \"2015-03\"\n\
         [[devices]]\npath = \"/dev/sdb\"\n",
    );
    let first = snapshot(&cfg, &stub(&dir), &store, "2026-12-26T08:00:00-08:00").expect("loads");
    assert_eq!(
        (first.written.len(), first.skipped.len()),
        (3, 0),
        "{first:?}"
    );
    let again = snapshot(&cfg, &stub(&dir), &store, "2026-12-27T08:00:00-08:00").expect("loads");
    assert!(again.written[0].contains("reading 2"), "{again:?}");

    let nvme = only_series(&store, "/dev/nvme0");
    assert_eq!(nvme.samples.len(), 2);
    let latest = nvme.samples.last().expect("a sample");
    assert_eq!(latest.kind.as_deref(), Some("nvme-ssd"));
    assert_eq!(latest.power_on_hours, Some(5398));
    assert!(
        latest
            .nvme
            .as_ref()
            .is_some_and(|n| n.percentage_used.is_some())
    );
    assert_eq!(latest.manufactured, None, "not configured, not guessed");

    let disk = only_series(&store, "/dev/sda");
    let latest = disk.samples.last().expect("a sample");
    assert_eq!(latest.kind.as_deref(), Some("hard-disk"));
    assert_eq!(latest.power_on_hours, Some(60243));
    assert_eq!(latest.manufactured.as_deref(), Some("2015-03"));
    assert!(
        latest
            .ata
            .as_ref()
            .is_some_and(|a| a.health.as_deref() == Some("passed"))
    );
    assert!(latest.nvme.is_none());

    let ssd = only_series(&store, "/dev/sdb");
    assert_eq!(ssd.samples[0].kind.as_deref(), Some("sata-ssd"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_unreadable_drive_is_skipped_unless_its_age_is_known() {
    let dir = scratch("unreadable");
    let store = dir.join("snapshots");
    let cfg = config(
        &dir,
        "[[devices]]\npath = \"/dev/sdx\"\n\
         [[devices]]\npath = \"/dev/sdy\"\nmanufactured = \"2012\"\n",
    );
    let out = snapshot(&cfg, &stub(&dir), &store, "2026-12-27T08:00:00-08:00").expect("loads");
    assert!(out.written.is_empty(), "{out:?}");
    assert_eq!(out.skipped.len(), 2);
    assert!(out.skipped[0].starts_with("skipped /dev/sdx"), "{out:?}");
    assert!(
        out.skipped[1].contains("/dev/sdy: stored without S.M.A.R.T. fields"),
        "{out:?}"
    );
    let old = only_series(&store, "/dev/sdy");
    let sample = &old.samples[0];
    assert_eq!(
        (sample.kind.as_deref(), sample.manufactured.as_deref()),
        (None, Some("2012"))
    );
    assert!(sample.nvme.is_none() && sample.ata.is_none());
    let series = std::fs::read_dir(&store).expect("store").flatten();
    let devices: Vec<_> = series
        .filter_map(|e| load(&e.path()).ok().flatten())
        .map(|s| s.device)
        // The store's lock file reads as an empty series.
        .filter(|device| !device.is_empty())
        .collect();
    assert_eq!(devices, ["/dev/sdy"], "nothing stored for sdx");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_manufacture_date_that_is_not_a_date_is_refused() {
    let dir = scratch("baddate");
    for bad in ["last year", "2015-13", "15", "2015-03-40", "2015-03-01-02"] {
        let cfg = config(
            &dir,
            &format!("[[devices]]\npath = \"/dev/sda\"\nmanufactured = \"{bad}\"\n"),
        );
        let err = snapshot(
            &cfg,
            &stub(&dir),
            &dir.join("s"),
            "2026-12-27T08:00:00-08:00",
        )
        .expect_err(bad);
        assert!(err.to_string().contains("manufactured"), "{bad}: {err}");
    }
    for good in ["2015", "2015-03", "2015-03-09"] {
        let cfg = config(
            &dir,
            &format!("[[devices]]\npath = \"/dev/sda\"\nmanufactured = \"{good}\"\n"),
        );
        assert!(
            snapshot(
                &cfg,
                &stub(&dir),
                &dir.join("s"),
                "2026-12-27T08:00:00-08:00"
            )
            .is_ok(),
            "{good}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}
