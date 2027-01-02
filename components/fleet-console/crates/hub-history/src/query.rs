//! Series for graphs, and the forecasts drawn from them.

use rusqlite::params;
use serde::Serialize;

use crate::record::Recorder;

/// One line of a graph: a node's metric about one subject.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Series {
    pub node: String,
    pub metric: String,
    pub subject: String,
    pub unit: String,
    /// (Unix seconds, value), oldest first.
    pub points: Vec<(i64, i64)>,
    /// The latest capacity the values are a share of (disk size, RAM,
    /// swap size), in the same unit; only in `graph`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<i64>,
    /// Days until free space runs out at the last 30 days' rate;
    /// only for falling free space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_in_days: Option<f64>,
    /// Change per day over the last 30 days (data written: GB a day).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_day: Option<f64>,
}

impl Recorder {
    /// The series of `metric` (and its `.max` and `.mean` when it
    /// is summarized per day) since `since`, with the last point
    /// before `since` too, so a line starts where it stood.
    pub fn history(
        &self,
        metric: &str,
        node: Option<&str>,
        since: i64,
    ) -> Result<Vec<Series>, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let fail = |e: rusqlite::Error| format!("history: {e}");
        let mut pick = conn
            .prepare(
                "SELECT id, node, metric, subject, unit FROM series
                 WHERE (metric = ?1 OR metric = ?1 || '.max' OR metric = ?1 || '.mean')
                   AND (?2 IS NULL OR node = ?2) ORDER BY node, subject, metric",
            )
            .map_err(fail)?;
        let found = pick
            .query_map(params![metric, node], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    Series {
                        node: row.get(1)?,
                        metric: row.get(2)?,
                        subject: row.get(3)?,
                        unit: row.get(4)?,
                        points: Vec::new(),
                        total: None,
                        full_in_days: None,
                        per_day: None,
                    },
                ))
            })
            .map_err(fail)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(fail)?;
        let mut points = conn
            .prepare(
                "SELECT k.t, p.value FROM points p JOIN ticks k ON k.id = p.tick
                 WHERE p.series = ?1 AND k.t >= coalesce((SELECT max(k2.t) FROM points p2
                   JOIN ticks k2 ON k2.id = p2.tick WHERE p2.series = ?1 AND k2.t <= ?2), ?2)
                 ORDER BY k.t",
            )
            .map_err(fail)?;
        let mut out = Vec::new();
        for (id, mut series) in found {
            series.points = points
                .query_map(params![id, since], |row| Ok((row.get(0)?, row.get(1)?)))
                .map_err(fail)?
                .collect::<Result<_, _>>()
                .map_err(fail)?;
            if !series.points.is_empty() {
                out.push(series);
            }
        }
        Ok(out)
    }

    /// `history` with what a graph needs beside the points: each
    /// line's capacity, the free-space forecast and the rate per day.
    pub fn graph(
        &self,
        metric: &str,
        node: Option<&str>,
        since: i64,
        now: i64,
    ) -> Result<Vec<Series>, String> {
        let base = metric.split('.').next().unwrap_or(metric);
        let total_of = match base {
            "free_space" => Some("fs_size"),
            "memory_used" => Some("memory_total"),
            "swap_used" => Some("swap_total"),
            _ => None,
        };
        let totals = match total_of {
            Some(name) => self.history(name, node, 0)?,
            None => Vec::new(),
        };
        let mut out = self.history(metric, node, since)?;
        for s in &mut out {
            s.total = totals
                .iter()
                .find(|t| t.node == s.node && (t.subject == s.subject || t.subject.is_empty()))
                .and_then(|t| t.points.last().map(|p| p.1));
            let recent: Vec<_> = s
                .points
                .iter()
                .copied()
                .filter(|p| p.0 >= now - 30 * 86_400)
                .collect();
            s.per_day = slope_per_day(&recent, now);
            if base == "free_space" {
                s.full_in_days = full_in_days(&s.points, now);
            }
        }
        Ok(out)
    }
}

/// The slope of a least-squares line through `points` held flat
/// to `now`, in units per day; `None` with under two distinct
/// times.
pub fn slope_per_day(points: &[(i64, i64)], now: i64) -> Option<f64> {
    let mut all: Vec<(f64, f64)> = points.iter().map(|&(t, v)| (t as f64, v as f64)).collect();
    if let Some(&(t, v)) = points.last()
        && now > t
    {
        all.push((now as f64, v as f64));
    }
    let n = all.len() as f64;
    let (mt, mv) = all
        .iter()
        .fold((0.0, 0.0), |(a, b), (t, v)| (a + t / n, b + v / n));
    let var: f64 = all.iter().map(|(t, _)| (t - mt).powi(2)).sum();
    if all.len() < 2 || var == 0.0 {
        return None;
    }
    let cov: f64 = all.iter().map(|(t, v)| (t - mt) * (v - mv)).sum();
    Some(cov / var * 86_400.0)
}

/// Days until a falling free-space line reaches zero, from the
/// last 30 days; `None` when it is not falling.
pub fn full_in_days(points: &[(i64, i64)], now: i64) -> Option<f64> {
    let recent: Vec<_> = points
        .iter()
        .copied()
        .filter(|&(t, _)| t >= now - 30 * 86_400)
        .collect();
    let slope = slope_per_day(if recent.len() >= 2 { &recent } else { points }, now)?;
    let free = points.last()?.1 as f64;
    (slope < 0.0).then(|| free / -slope)
}
