//! The indicators of one drive, from its latest stored wear
//! reading and the rates over its history (STA-1..3, STA-12,
//! STA-13). What a drive does not report is gray, with the
//! reason.

use catalog_types::{DriveWear, Indicator, Level};
use chrono::DateTime;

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
    let mut found = wear(drive, limits, &subject);
    found.extend(condition(drive, limits, &subject));
    found.push(age(drive, limits, &subject, now));
    for indicator in &mut found {
        indicator.measured_at = Some(drive.collected_at.clone());
    }
    found
}

/// Wear used, wear rate, and the time left at that rate.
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
    vec![used, rate, left]
}

/// Spare blocks against the vendor's line, and the health flags.
fn condition(drive: &DriveWear, limits: &DriveLimits, subject: &str) -> Vec<Indicator> {
    let mut found = Vec::new();
    if let (Some(spare), Some(line)) = (drive.spare_pct, drive.spare_threshold_pct) {
        let text = format!("{spare:.0}% spare, vendor alarm at {line:.0}%");
        let mut made = measured(
            "spare",
            "Spare blocks",
            subject,
            judge(spare - line, limits.spare),
            spare,
            text,
        );
        made.limits = Some(limits_text(limits.spare, " points above the alarm"));
        found.push(made);
    }
    let failed = drive.health.as_deref().is_some_and(|h| h != "passed");
    let errors = drive.media_errors;
    let health = match (failed, errors, &drive.health) {
        (true, _, _) => measured(
            "drive-health",
            "Drive health",
            subject,
            Level::Red,
            1.0,
            "S.M.A.R.T. verdict: failed".to_string(),
        ),
        (false, Some(n), _) if n > 0 => measured(
            "drive-health",
            "Drive health",
            subject,
            Level::Yellow,
            n as f64,
            format!("{n} media errors"),
        ),
        (false, Some(_), _) => measured(
            "drive-health",
            "Drive health",
            subject,
            Level::Green,
            0.0,
            "no media errors".to_string(),
        ),
        (false, None, Some(_)) => measured(
            "drive-health",
            "Drive health",
            subject,
            Level::Green,
            0.0,
            "S.M.A.R.T. verdict: passed".to_string(),
        ),
        (false, None, None) => gray(
            "drive-health",
            "Drive health",
            subject,
            "this drive reports no health verdict or error count",
        ),
    };
    found.push(health);
    found
}

/// How old the latest reading is: a stale reading makes every
/// other indicator of the drive stale.
fn age(drive: &DriveWear, limits: &DriveLimits, subject: &str, now: &str) -> Indicator {
    let parse = |stamp: &str| DateTime::parse_from_rfc3339(stamp).ok();
    let Some((taken, now)) = parse(&drive.collected_at).zip(parse(now)) else {
        return gray(
            "snapshot-age",
            "Wear reading age",
            subject,
            "the time of the reading cannot be read",
        );
    };
    let days = ((now - taken).num_seconds() as f64 / 86_400.0).max(0.0);
    let text = if days < 1.0 {
        format!("{:.0} hours old", days * 24.0)
    } else {
        match days.round() as u64 {
            1 => "1 day old".to_string(),
            whole => format!("{whole} days old"),
        }
    };
    let mut made = measured(
        "snapshot-age",
        "Wear reading age",
        subject,
        judge(days, limits.snapshot_age),
        days,
        text,
    );
    made.limits = Some(limits_text(limits.snapshot_age, " days"));
    made
}
