//! Wear velocity from hand-built series.

use wear_forecast::velocity::{Basis, velocity};
use wear_store::sample::{AtaSample, NvmeSample, Sample};
use wear_store::series::Series;

fn nvme(stamp: &str, wear: Option<f64>, tb: Option<f64>) -> Sample {
    let mut sample = Sample::new(stamp, "large12", "/dev/nvme0").expect("valid");
    sample.nvme = Some(NvmeSample {
        percentage_used: wear,
        data_units_written_tb: tb,
        ..NvmeSample::default()
    });
    sample
}

fn series(samples: Vec<Sample>) -> Series {
    Series {
        host: "large12".into(),
        device: "/dev/nvme0".into(),
        serial: None,
        samples,
    }
}

fn close(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-9)
}

#[test]
fn the_rate_follows_writes_not_the_ticks_of_the_wear_counter() {
    // 10 days, 1 TB written, the counter did not move from 20%.
    // Lifetime: 20% for 40 TB, so 0.5 points per TB.
    let steady = series(vec![
        nvme("2026-12-01T08:00:00-08:00", Some(20.0), Some(39.0)),
        nvme("2026-12-06T08:00:00-08:00", Some(20.0), Some(39.4)),
        nvme("2026-12-11T08:00:00-08:00", Some(20.0), Some(40.0)),
    ]);
    let v = velocity(&steady, 30.0).expect("velocity");
    assert_eq!((v.samples, v.basis), (3, Some(Basis::Writes)));
    assert!(close(Some(v.span_days), 10.0));
    assert!(close(v.tb_per_day, 0.1), "{v:?}");
    assert!(close(v.wear_pct_per_day, 0.05), "{v:?}");
    // The month the counter ticks gives the same rate, not a jump.
    let ticked = series(vec![
        nvme("2026-12-01T08:00:00-08:00", Some(19.0), Some(39.0)),
        nvme("2026-12-11T08:00:00-08:00", Some(20.0), Some(40.0)),
    ]);
    assert!(close(
        velocity(&ticked, 30.0).expect("velocity").wear_pct_per_day,
        0.05
    ));
}

#[test]
fn without_writes_the_slope_of_the_wear_reading_is_used() {
    let only_wear = series(vec![
        nvme("2026-11-01T00:00:00Z", Some(10.0), None),
        nvme("2026-11-21T00:00:00Z", Some(12.0), None),
    ]);
    let v = velocity(&only_wear, 30.0).expect("velocity");
    assert_eq!((v.basis, v.tb_per_day), (Some(Basis::WearReadings), None));
    assert!(close(v.wear_pct_per_day, 0.1));
    // A new drive at 0% has no wear per TB yet: the slope, zero.
    let fresh = series(vec![
        nvme("2026-11-01T00:00:00Z", Some(0.0), Some(0.1)),
        nvme("2026-11-11T00:00:00Z", Some(0.0), Some(0.6)),
    ]);
    let v = velocity(&fresh, 30.0).expect("velocity");
    assert_eq!(v.basis, Some(Basis::WearReadings));
    assert!(close(v.wear_pct_per_day, 0.0) && close(v.tb_per_day, 0.05));
}

#[test]
fn only_the_window_counts() {
    let long = series(vec![
        nvme("2026-01-01T00:00:00Z", Some(1.0), Some(1.0)),
        nvme("2026-11-11T00:00:00Z", Some(10.0), Some(20.0)),
        nvme("2026-12-01T00:00:00Z", Some(10.0), Some(22.0)),
    ]);
    let v = velocity(&long, 30.0).expect("velocity");
    assert_eq!(v.samples, 2);
    assert!(close(Some(v.span_days), 20.0) && close(v.tb_per_day, 0.1));
    let all = velocity(&long, 400.0).expect("velocity");
    assert_eq!(all.samples, 3);
}

#[test]
fn too_little_history_is_a_reason_not_a_number() {
    let empty = velocity(&series(vec![]), 30.0).expect_err("no rate");
    assert!(empty.contains("no wear readings"));
    let one = velocity(
        &series(vec![nvme("2026-12-01T00:00:00Z", Some(5.0), Some(3.0))]),
        30.0,
    );
    assert!(one.expect_err("no rate").contains("has 1 over 0.0 days"));
    let same_day = series(vec![
        nvme("2026-12-01T00:00:00Z", Some(5.0), Some(3.0)),
        nvme("2026-12-01T09:00:00Z", Some(5.0), Some(3.1)),
    ]);
    assert!(velocity(&same_day, 30.0).is_err());
    // Old history outside the window does not help.
    let stale = series(vec![
        nvme("2026-01-01T00:00:00Z", Some(5.0), Some(3.0)),
        nvme("2026-12-01T00:00:00Z", Some(6.0), Some(4.0)),
    ]);
    assert!(velocity(&stale, 30.0).is_err());
}

#[test]
fn odd_series_give_no_rate_rather_than_a_wrong_one() {
    // A counter that went down (drive swapped, bad reading).
    let down = series(vec![
        nvme("2026-12-01T00:00:00Z", Some(30.0), Some(50.0)),
        nvme("2026-12-11T00:00:00Z", Some(2.0), Some(1.0)),
    ]);
    let v = velocity(&down, 30.0).expect("velocity");
    assert_eq!(
        (v.wear_pct_per_day, v.tb_per_day, v.basis),
        (None, None, None)
    );
    // An ATA drive reports neither.
    let mut ata = Sample::new("2026-12-01T00:00:00Z", "large12", "/dev/sda").expect("valid");
    ata.ata = Some(AtaSample::default());
    let mut later = ata.clone();
    later.collected_at = "2026-12-05T00:00:00Z".to_string();
    let v = velocity(&series(vec![ata, later]), 30.0).expect("velocity");
    assert_eq!((v.wear_pct_per_day, v.basis), (None, None));
    // A sample with an unreadable time is left out.
    let mut bad = nvme("2026-12-01T00:00:00Z", Some(1.0), Some(1.0));
    bad.collected_at = "yesterday".to_string();
    let v = velocity(
        &series(vec![
            bad,
            nvme("2026-12-02T00:00:00Z", Some(1.0), Some(1.0)),
            nvme("2026-12-04T00:00:00Z", Some(1.0), Some(1.2)),
        ]),
        30.0,
    );
    assert_eq!(v.expect("velocity").samples, 2);
}
