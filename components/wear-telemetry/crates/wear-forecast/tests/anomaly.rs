//! Unusual readings from hand-built series.

use wear_forecast::anomaly::unusual;
use wear_store::sample::{NvmeSample, Sample};
use wear_store::series::Series;

fn reading(stamp: &str, wear: f64, tb: f64, hours: u64) -> Sample {
    let mut sample = Sample::new(stamp, "large12", "/dev/nvme0").expect("valid");
    sample.power_on_hours = Some(hours);
    sample.temperature_c = Some(40.0);
    sample.nvme = Some(NvmeSample {
        percentage_used: Some(wear),
        available_spare_pct: Some(100.0),
        data_units_written_tb: Some(tb),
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

#[test]
fn ordinary_history_has_nothing_unusual() {
    let fine = series(vec![
        reading("2026-12-01T08:00:00Z", 12.0, 40.0, 5000),
        reading("2026-12-02T08:00:00Z", 12.0, 40.2, 5024),
    ]);
    assert_eq!(unusual(&fine), Vec::<String>::new());
    assert!(unusual(&series(vec![])).is_empty());
    assert!(unusual(&series(vec![reading("2026-12-01T08:00:00Z", 1.0, 1.0, 1)])).is_empty());
}

#[test]
fn values_outside_their_range_are_named() {
    let mut odd = reading("2026-12-01T08:00:00Z", 104.0, 40.0, 5000);
    odd.temperature_c = Some(-12.0);
    odd.nvme.as_mut().expect("nvme").available_spare_pct = Some(130.0);
    let found = unusual(&series(vec![odd]));
    assert_eq!(
        found,
        [
            "wear used reads 104%, outside 0 to 100",
            "spare reads 130%, outside 0 to 100",
            "temperature reads -12 C, outside 0 to 90",
        ]
    );
}

#[test]
fn counters_that_went_down_and_impossible_jumps_are_named() {
    let down = series(vec![
        reading("2026-12-01T08:00:00Z", 30.0, 50.0, 9000),
        reading("2026-12-02T08:00:00Z", 2.0, 1.0, 100),
    ]);
    assert_eq!(
        unusual(&down),
        [
            "wear used went down, from 30 to 2",
            "terabytes written went down, from 50 to 1",
            "power-on hours went down, from 9000 to 100",
        ]
    );
    let jump = series(vec![
        reading("2026-12-01T08:00:00Z", 10.0, 50.0, 9000),
        reading("2026-12-02T08:00:00Z", 35.0, 51.0, 9500),
    ]);
    assert_eq!(
        unusual(&jump),
        [
            "power-on hours rose by 500 in 24 hours between readings",
            "wear used jumped from 10% to 35% in 24 hours",
        ]
    );
    // The same rise over a month is ordinary.
    let slow = series(vec![
        reading("2026-11-01T08:00:00Z", 10.0, 50.0, 9000),
        reading("2026-12-01T08:00:00Z", 22.0, 90.0, 9500),
    ]);
    assert!(unusual(&slow).is_empty());
}
