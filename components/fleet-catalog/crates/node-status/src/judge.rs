//! A measured value against its limits.

use catalog_types::{Indicator, Level};

use crate::rules::Limits;

/// The level of `value`. Red above yellow means higher is worse,
/// red below yellow that lower is worse; a value on a limit takes
/// the worse level. A value or limit that is not a number is
/// gray: not judged, never green.
pub fn judge(value: f64, limits: Limits) -> Level {
    if value.is_nan() || limits.yellow.is_nan() || limits.red.is_nan() {
        return Level::Gray;
    }
    let reached = |limit: f64| {
        if limits.red >= limits.yellow {
            value >= limit
        } else {
            value <= limit
        }
    };
    match (reached(limits.red), reached(limits.yellow)) {
        (true, _) => Level::Red,
        (false, true) => Level::Yellow,
        (false, false) => Level::Green,
    }
}

/// The limits as a person reads them: "yellow from 50%, red from
/// 80%" or "yellow at 36 months or less, red at 12 or less".
pub fn limits_text(limits: Limits, unit: &str) -> String {
    let Limits { yellow, red } = limits;
    if red >= yellow {
        format!("yellow from {yellow}{unit}, red from {red}{unit}")
    } else {
        format!("yellow at {yellow}{unit} or less, red at {red}{unit} or less")
    }
}

/// An indicator that was measured.
pub fn measured(
    id: &str,
    label: &str,
    subject: &str,
    level: Level,
    value: f64,
    text: String,
) -> Indicator {
    Indicator {
        id: id.to_string(),
        subject: subject.to_string(),
        name: None,
        label: label.to_string(),
        level,
        value: Some(value),
        text,
        limits: None,
        measured_at: None,
        advice: None,
        trend: None,
    }
}

/// An indicator that could not be measured, with the reason.
pub fn gray(id: &str, label: &str, subject: &str, why: &str) -> Indicator {
    Indicator {
        id: id.to_string(),
        subject: subject.to_string(),
        name: None,
        label: label.to_string(),
        level: Level::Gray,
        value: None,
        text: why.to_string(),
        limits: None,
        measured_at: None,
        advice: None,
        trend: None,
    }
}

/// The word for a level, for text output and for readers who do
/// not tell the colors apart (STA-8).
pub fn word(level: Level) -> &'static str {
    match level {
        Level::Green => "ok",
        Level::Yellow => "ATTENTION",
        Level::Red => "ACTION",
        Level::Gray => "unknown",
    }
}
