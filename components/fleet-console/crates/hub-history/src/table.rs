//! The metrics the hub tracks, with their units and thresholds.

/// How a metric is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A point when the value moved by the threshold.
    Step,
    /// Noisy: the day's maximum and mean, as `<name>.max` and
    /// `<name>.mean`, each when it moved by the threshold.
    Daily,
}

/// One tracked metric.
#[derive(Debug, Clone, Copy)]
pub struct Metric {
    pub name: &'static str,
    /// The unit values are stored in.
    pub unit: &'static str,
    pub kind: Kind,
    /// Smallest change worth a point, in the unit.
    pub step: i64,
    /// Or this many tenths of a percent of the reading's total,
    /// when that is larger.
    pub permille: i64,
}

const fn m(name: &'static str, unit: &'static str, kind: Kind, step: i64, permille: i64) -> Metric {
    Metric {
        name,
        unit,
        kind,
        step,
        permille,
    }
}

/// Every tracked metric. Changing a threshold changes only what
/// is written from then on.
pub const METRICS: &[Metric] = &[
    m("online", "flag", Kind::Step, 1, 0),
    m("free_space", "MiB", Kind::Step, 1024, 0),
    m("fs_size", "MiB", Kind::Step, 1024, 0),
    m("build_output", "MiB", Kind::Step, 1024, 0),
    m("checkouts", "count", Kind::Step, 1, 0),
    m("wear_used", "tenths of %", Kind::Step, 10, 0),
    m("data_written", "GB", Kind::Step, 10, 0),
    m("spare", "tenths of %", Kind::Step, 10, 0),
    m("media_errors", "count", Kind::Step, 1, 0),
    m("power_on_hours", "hours", Kind::Step, 24, 0),
    m("memory_total", "MiB", Kind::Step, 1, 0),
    m("swap_total", "MiB", Kind::Step, 256, 0),
    m("memory_used", "MiB", Kind::Daily, 1024, 50),
    m("swap_used", "MiB", Kind::Daily, 256, 0),
    m("load", "hundredths", Kind::Daily, 50, 0),
    m("drive_temperature", "tenths of C", Kind::Daily, 20, 0),
];

/// The metric of this name; a daily series (`memory_used.max`)
/// names its metric before the dot.
pub fn metric(name: &str) -> Option<&'static Metric> {
    let base = name.split('.').next().unwrap_or(name);
    METRICS.iter().find(|m| m.name == base)
}

/// The change a new point needs: the metric's step or its share
/// of `total`, whichever is larger, times `scale` (a series that
/// wrote too much has its threshold doubled).
pub fn threshold(metric: &Metric, total: Option<i64>, scale: i64) -> i64 {
    let share = total.map_or(0, |t| t * metric.permille / 1000);
    metric.step.max(share).max(1) * scale.max(1)
}
