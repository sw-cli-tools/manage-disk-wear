//! How fast a drive wears, from its stored samples.
//!
//! NVMe reports wear as a whole percentage, which moves one
//! point at a time: over a month a healthy drive shows a slope
//! of zero, and in the month the counter ticks, a slope of one.
//! Bytes written move all the time. So where a drive reports
//! both, the wear rate is the recent write rate times the wear
//! each terabyte has cost this drive over its life so far; the
//! plain slope of the percentage is the fallback.

use chrono::DateTime;
use wear_store::series::Series;

/// Shortest span a rate is taken over. Two samples minutes apart
/// say nothing about a month.
pub const MIN_SPAN_DAYS: f64 = 1.0;

/// What the rate was worked out from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// Recent write rate times lifetime wear per terabyte.
    Writes,
    /// The slope of the wear percentage itself.
    WearReadings,
}

/// The wear velocity of one drive over a window.
#[derive(Debug, Clone, PartialEq)]
pub struct Velocity {
    /// Days between the first and last sample used.
    pub span_days: f64,
    /// How many samples lie in the window.
    pub samples: usize,
    /// Terabytes written per day, when the drive reports writes.
    pub tb_per_day: Option<f64>,
    /// Wear in percentage points per day, when it can be told.
    pub wear_pct_per_day: Option<f64>,
    /// What `wear_pct_per_day` was worked out from.
    pub basis: Option<Basis>,
}

/// The velocity over the last `window_days` of `series`, counted
/// back from its newest sample. `Err` says why there is none:
/// too few samples, or too short a span. Samples whose time does
/// not parse are left out.
pub fn velocity(series: &Series, window_days: f64) -> Result<Velocity, String> {
    let timed = series.samples.iter().filter_map(|sample| {
        let at = DateTime::parse_from_rfc3339(&sample.collected_at).ok()?;
        Some((at, sample.nvme.as_ref()))
    });
    let timed: Vec<_> = timed.collect();
    let Some((newest, last)) = timed.last().copied() else {
        return Err("no wear readings stored".to_string());
    };
    let days = |at: DateTime<_>| (newest - at).num_seconds() as f64 / 86_400.0;
    let window: Vec<_> = timed
        .iter()
        .filter(|(at, _)| days(*at) <= window_days)
        .collect();
    let (oldest, first) = *window[0];
    let span_days = days(oldest);
    if window.len() < 2 || span_days < MIN_SPAN_DAYS {
        return Err(format!(
            "needs two wear readings at least a day apart within {window_days:.0} days; has {} over {span_days:.1} days",
            window.len()
        ));
    }
    let change = |get: fn(&wear_store::sample::NvmeSample) -> Option<f64>| {
        let (from, to) = (first.and_then(get)?, last.and_then(get)?);
        // A counter that went down is a replaced drive or a bad
        // reading: no rate, rather than a negative one.
        (to >= from).then(|| (to - from) / span_days)
    };
    let tb_per_day = change(|n| n.data_units_written_tb);
    let direct = change(|n| n.percentage_used);
    let lifetime = last.and_then(|n| Some((n.percentage_used?, n.data_units_written_tb?)));
    let per_tb = lifetime
        .filter(|(wear, tb)| *wear > 0.0 && *tb > 0.0)
        .map(|(wear, tb)| wear / tb);
    let by_writes = tb_per_day.zip(per_tb).map(|(tb, each)| tb * each);
    let basis = match (by_writes, direct) {
        (Some(_), _) => Some(Basis::Writes),
        (None, Some(_)) => Some(Basis::WearReadings),
        (None, None) => None,
    };
    Ok(Velocity {
        span_days,
        samples: window.len(),
        tb_per_day,
        wear_pct_per_day: by_writes.or(direct),
        basis,
    })
}
