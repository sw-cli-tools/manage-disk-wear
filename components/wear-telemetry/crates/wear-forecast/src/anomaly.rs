//! Readings that cannot be right (`docs/features.md` STA-28): a
//! counter that went down, a value outside its range, a jump no
//! drive could make. They are reported, not trusted and not
//! dropped: the caller shows them as "unexpected".

use chrono::DateTime;
use wear_store::series::Series;

/// Most wear a drive could plausibly gain between two readings
/// less than two days apart, in percentage points.
const WEAR_JUMP_POINTS: f64 = 10.0;

/// What is unusual about the newest sample of `series`, by
/// itself and against the one before it. Empty when nothing is.
pub fn unusual(series: &Series) -> Vec<String> {
    let mut found = Vec::new();
    let Some(last) = series.samples.last() else {
        return found;
    };
    let nvme = last.nvme.as_ref();
    let out_of = |name: &str, value: Option<f64>, low: f64, high: f64, unit: &str| {
        value
            .filter(|v| !(low..=high).contains(v))
            .map(|v| format!("{name} reads {v}{unit}, outside {low} to {high}"))
    };
    found.extend(out_of(
        "wear used",
        nvme.and_then(|n| n.percentage_used),
        0.0,
        100.0,
        "%",
    ));
    found.extend(out_of(
        "spare",
        nvme.and_then(|n| n.available_spare_pct),
        0.0,
        100.0,
        "%",
    ));
    found.extend(out_of("temperature", last.temperature_c, 0.0, 90.0, " C"));
    let Some(before) = series.samples.iter().rev().nth(1) else {
        return found;
    };
    let was = before.nvme.as_ref();
    let fell = |name: &str, from: Option<f64>, to: Option<f64>| {
        from.zip(to)
            .filter(|(from, to)| to < from)
            .map(|(from, to)| format!("{name} went down, from {from} to {to}"))
    };
    let (wear_was, wear_is) = (
        was.and_then(|n| n.percentage_used),
        nvme.and_then(|n| n.percentage_used),
    );
    found.extend(fell("wear used", wear_was, wear_is));
    let written =
        |n: Option<&wear_store::sample::NvmeSample>| n.and_then(|n| n.data_units_written_tb);
    found.extend(fell("terabytes written", written(was), written(nvme)));
    let hours = |h: Option<u64>| h.map(|h| h as f64);
    found.extend(fell(
        "power-on hours",
        hours(before.power_on_hours),
        hours(last.power_on_hours),
    ));
    let parse = |stamp: &str| DateTime::parse_from_rfc3339(stamp).ok();
    let Some(elapsed) = parse(&before.collected_at).zip(parse(&last.collected_at)) else {
        return found;
    };
    let elapsed_hours = (elapsed.1 - elapsed.0).num_seconds() as f64 / 3600.0;
    if let Some((from, to)) = before.power_on_hours.zip(last.power_on_hours) {
        let gained = to as f64 - from as f64;
        // A day of slack: the counter ticks in whole hours and
        // clocks drift.
        if elapsed_hours >= 0.0 && gained > elapsed_hours + 24.0 {
            found.push(format!(
                "power-on hours rose by {gained:.0} in {elapsed_hours:.0} hours between readings"
            ));
        }
    }
    let jumped = wear_was
        .zip(wear_is)
        .filter(|(from, to)| (0.0..48.0).contains(&elapsed_hours) && to - from > WEAR_JUMP_POINTS);
    if let Some((from, to)) = jumped {
        found.push(format!(
            "wear used jumped from {from}% to {to}% in {elapsed_hours:.0} hours"
        ));
    }
    found
}
