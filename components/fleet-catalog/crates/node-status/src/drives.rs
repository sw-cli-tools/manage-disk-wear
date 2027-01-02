//! The indicators of one drive, from its latest stored reading
//! and the rates over its history (STA-1..3, STA-12, STA-13,
//! STA-26..29). Which indicators a drive has follows from what
//! it is and what it reports (STA-27): an NVMe SSD has wear
//! lines, a hard disk has sector counts and power-on hours, and
//! every drive has an age. A line a kind cannot have is left
//! out; one it should have but does not report is gray, with the
//! reason.

use catalog_types::{DriveWear, Indicator, Level, label_text};
use chrono::{DateTime, NaiveDate};

use crate::judge::{gray, judge, limits_text, measured};
use crate::rules::DriveLimits;

/// Past this many months, time left is "more than 10 years".
const FAR_MONTHS: f64 = 120.0;

/// Every indicator of `drive`, judged at the time `now`
/// (RFC 3339).
pub fn indicators(drive: &DriveWear, limits: &DriveLimits, now: &str) -> Vec<Indicator> {
    let subject = match &drive.model {
        Some(model) => format!("{} ({model})", drive.device),
        None => drive.device.clone(),
    };
    let mut found = match drive.kind.as_deref() {
        Some("nvme-ssd") => wear(drive, limits, &subject),
        Some("sata-ssd") => {
            let why = "SATA wear attributes differ by vendor and are not read yet";
            vec![gray("wear-used", "Wear used", &subject, why)]
        }
        _ => Vec::new(),
    };
    found.extend(condition(drive, limits, &subject));
    found.extend(life(drive, limits, &subject, now));
    found.extend(freshness(drive, limits, &subject, now));
    for indicator in &mut found {
        indicator.measured_at = Some(drive.collected_at.clone());
        indicator.name = Some(label_text(&drive.labels));
    }
    found
}

/// Wear used, wear rate, the time left at that rate, and the
/// spare blocks against the vendor's line (NVMe).
fn wear(drive: &DriveWear, limits: &DriveLimits, subject: &str) -> Vec<Indicator> {
    let used = match drive.wear_pct {
        Some(pct) => {
            let level = judge(pct, limits.wear_used);
            let mut made = measured(
                "wear-used",
                "Wear used",
                subject,
                level,
                pct,
                format!("{pct:.0}%"),
            );
            made.limits = Some(limits_text(limits.wear_used, "%"));
            made
        }
        None => gray(
            "wear-used",
            "Wear used",
            subject,
            "this drive reports no wear percentage",
        ),
    };
    let writes = drive
        .written_tb_per_month
        .map(|tb| format!("{tb:.2} TB/month written"));
    let over = drive.rate_days.map(|days| format!("over {days:.0} days"));
    let detail: Vec<String> = writes.into_iter().chain(over).collect();
    let rate = match (drive.wear_pct_per_month, &drive.rate_unknown) {
        (Some(rate), _) => {
            let text = format!("{rate:.2} points/month ({})", detail.join(", "));
            let mut made = measured(
                "wear-rate",
                "Wear rate",
                subject,
                judge(rate, limits.wear_rate),
                rate,
                text,
            );
            made.limits = Some(limits_text(limits.wear_rate, " points/month"));
            made
        }
        (None, Some(why)) => gray("wear-rate", "Wear rate", subject, why),
        (None, None) if detail.len() == 2 => gray(
            "wear-rate",
            "Wear rate",
            subject,
            &format!(
                "no wear percentage to take a rate from ({})",
                detail.join(", ")
            ),
        ),
        (None, None) => gray(
            "wear-rate",
            "Wear rate",
            subject,
            "this drive reports neither wear nor bytes written",
        ),
    };
    let end = limits.wear_used.red;
    let left = match (drive.wear_pct, drive.wear_pct_per_month) {
        (Some(pct), Some(rate)) => {
            let months = if pct >= end {
                0.0
            } else if rate > 0.0 {
                (end - pct) / rate
            } else {
                f64::INFINITY
            };
            let text = if pct >= end {
                format!("already at or past {end:.0}% wear")
            } else if months > FAR_MONTHS {
                format!("more than 10 years to {end:.0}% wear")
            } else {
                format!("{months:.0} months to {end:.0}% wear")
            };
            let mut made = measured(
                "time-left",
                "Time left",
                subject,
                judge(months, limits.time_left),
                months.min(FAR_MONTHS),
                text,
            );
            made.limits = Some(limits_text(limits.time_left, " months"));
            made
        }
        _ => gray(
            "time-left",
            "Time left",
            subject,
            "needs a wear percentage and a wear rate",
        ),
    };
    let trend = |unit: &str, points: &[catalog_types::TrendPoint]| {
        (points.len() >= 2).then(|| catalog_types::Trend {
            unit: unit.to_string(),
            points: points.to_vec(),
        })
    };
    let (mut used, mut rate) = (used, rate);
    used.trend = trend("% used", &drive.wear_history);
    rate.trend = trend("TB written", &drive.written_history);
    let mut found = vec![used, rate, left];
    if let (Some(spare), Some(line)) = (drive.spare_pct, drive.spare_threshold_pct) {
        let text = format!("{spare:.0}% spare, vendor alarm at {line:.0}%");
        let level = judge(spare - line, limits.spare);
        let mut made = measured("spare", "Spare blocks", subject, level, spare, text);
        made.limits = Some(limits_text(limits.spare, " points above the alarm"));
        found.push(made);
    }
    found
}

/// The health flags, and the bad sectors of an ATA drive.
fn condition(drive: &DriveWear, limits: &DriveLimits, subject: &str) -> Vec<Indicator> {
    let (id, label) = ("drive-health", "Drive health");
    let failed = drive.health.as_deref().is_some_and(|h| h != "passed");
    let logged = drive.error_log_count.filter(|n| *n > 0);
    let media = drive.media_errors.filter(|n| *n > 0);
    let said = drive.health.is_some() || drive.media_errors.is_some();
    let health = match (failed, media.or(logged), said) {
        (true, ..) => {
            let text = "S.M.A.R.T. verdict: failed".to_string();
            measured(id, label, subject, Level::Red, 1.0, text)
        }
        (false, Some(n), _) => {
            let what = if media.is_some() {
                "media errors"
            } else {
                "errors in the drive's own log"
            };
            measured(
                id,
                label,
                subject,
                Level::Yellow,
                n as f64,
                format!("{n} {what}"),
            )
        }
        (false, None, true) => {
            let text = match &drive.health {
                Some(_) => "S.M.A.R.T. verdict: passed",
                None => "no media errors",
            };
            measured(id, label, subject, Level::Green, 0.0, text.to_string())
        }
        (false, None, false) if drive.kind.is_none() => {
            gray(id, label, subject, "no S.M.A.R.T. reading from this drive")
        }
        (false, None, false) => gray(
            id,
            label,
            subject,
            "this drive reports no health verdict or error count",
        ),
    };
    let mut found = vec![health];
    let sectors = [
        drive.reallocated_sectors,
        drive.pending_sectors,
        drive.uncorrectable_sectors,
    ];
    let ata = matches!(drive.kind.as_deref(), Some("hard-disk" | "sata-ssd"));
    if sectors.iter().any(Option::is_some) {
        let [moved, pending, lost] = sectors.map(|n| n.unwrap_or(0));
        let total = (moved + pending + lost) as f64;
        let text = format!("{moved} reallocated, {pending} pending, {lost} uncorrectable");
        let level = judge(total, limits.bad_sectors);
        let mut made = measured("bad-sectors", "Bad sectors", subject, level, total, text);
        made.limits = Some(limits_text(limits.bad_sectors, " sectors"));
        found.push(made);
    } else if ata {
        found.push(gray(
            "bad-sectors",
            "Bad sectors",
            subject,
            "this drive reports no sector counts",
        ));
    }
    if let Some(celsius) = drive.temperature_c {
        let level = judge(celsius, limits.temperature);
        let (id, label) = ("drive-temperature", "Drive temperature");
        let mut made = measured(
            id,
            label,
            subject,
            level,
            celsius,
            format!("{celsius:.0} C"),
        );
        made.limits = Some(limits_text(limits.temperature, " C"));
        found.push(made);
    }
    found
}

/// The drive's age against its service life, from the configured
/// manufacture date, and a hard disk's power-on hours.
fn life(drive: &DriveWear, limits: &DriveLimits, subject: &str, now: &str) -> Vec<Indicator> {
    let (id, label) = ("drive-age", "Drive age");
    // A date given as a year or a month counts from its start:
    // the drive is at least that old.
    let made_on = drive.manufactured.as_deref().and_then(|text| {
        let mut parts = text.split('-').map(str::parse::<u32>);
        let year = parts.next()?.ok()?;
        let month = parts.next().map_or(Some(1), Result::ok)?;
        let day = parts.next().map_or(Some(1), Result::ok)?;
        NaiveDate::from_ymd_opt(year as i32, month, day)
    });
    let today = DateTime::parse_from_rfc3339(now)
        .ok()
        .map(|t| t.date_naive());
    let age = match (&drive.manufactured, made_on.zip(today)) {
        (None, _) => {
            let why = "no manufacture date recorded: add manufactured = \"YYYY-MM\" to this drive in the fleet layout";
            gray(id, label, subject, why)
        }
        (Some(text), None) => gray(
            id,
            label,
            subject,
            &format!("manufacture date {text:?} cannot be read"),
        ),
        (Some(text), Some((made_on, today))) => {
            let years = ((today - made_on).num_days() as f64 / 365.25).max(0.0);
            let level = judge(years, limits.service_life);
            let shown = format!("{years:.1} years old (made {text})");
            let mut made = measured(id, label, subject, level, years, shown);
            made.limits = Some(limits_text(limits.service_life, " years"));
            made
        }
    };
    let mut found = vec![age];
    let (id, label) = ("power-on-hours", "Power-on hours");
    match (drive.kind.as_deref(), drive.power_on_hours) {
        (Some("hard-disk"), Some(hours)) => {
            let text = format!(
                "{hours} hours powered on ({:.1} years)",
                hours as f64 / 8766.0
            );
            let level = judge(hours as f64, limits.power_on_hours);
            let mut made = measured(id, label, subject, level, hours as f64, text);
            made.limits = Some(limits_text(limits.power_on_hours, " hours"));
            found.push(made);
        }
        (Some("hard-disk"), None) => {
            found.push(gray(
                id,
                label,
                subject,
                "this hard disk reports no power-on hours",
            ));
        }
        _ => {}
    }
    found
}

/// How old the latest reading is (a stale reading makes every
/// other indicator of the drive stale), and what is unusual
/// about it: each oddity is yellow, not trusted and not dropped.
fn freshness(drive: &DriveWear, limits: &DriveLimits, subject: &str, now: &str) -> Vec<Indicator> {
    let (id, label) = ("snapshot-age", "Reading age");
    let parse = |stamp: &str| DateTime::parse_from_rfc3339(stamp).ok();
    let mut odd = drive.unexpected.clone();
    let age = match parse(&drive.collected_at).zip(parse(now)) {
        None => gray(id, label, subject, "the time of the reading cannot be read"),
        Some((taken, now)) => {
            let days = (now - taken).num_seconds() as f64 / 86_400.0;
            // More than an hour ahead of this node's clock.
            if days < -1.0 / 24.0 {
                odd.push(format!(
                    "the reading is dated in the future ({})",
                    drive.collected_at
                ));
            }
            let days = days.max(0.0);
            let text = match days {
                d if d < 1.0 => format!("{:.0} hours old", d * 24.0),
                d if d.round() == 1.0 => "1 day old".to_string(),
                d => format!("{d:.0} days old"),
            };
            let level = judge(days, limits.snapshot_age);
            let mut made = measured(id, label, subject, level, days, text);
            made.limits = Some(limits_text(limits.snapshot_age, " days"));
            made
        }
    };
    let unexpected = |what: String| {
        measured(
            "unexpected",
            "Unexpected reading",
            subject,
            Level::Yellow,
            1.0,
            what,
        )
    };
    std::iter::once(age)
        .chain(odd.into_iter().map(unexpected))
        .collect()
}
