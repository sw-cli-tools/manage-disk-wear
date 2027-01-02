//! The recorder: turns each node view into the few points that
//! changed.

use std::path::Path;
use std::sync::{Arc, Mutex};

use catalog_types::NodeView;
use rusqlite::{Connection, OptionalExtension, params};

use crate::db;
use crate::readings::{Reading, readings};
use crate::table::{Kind, metric, threshold};

/// Shared handle on the history file.
#[derive(Debug, Clone)]
pub struct Recorder {
    pub(crate) conn: Arc<Mutex<Connection>>,
}

impl Recorder {
    /// Open (or create) the history at `path`.
    pub fn open(path: &Path) -> Result<Self, String> {
        Ok(Self {
            conn: Arc::new(Mutex::new(db::open(path)?)),
        })
    }

    /// Record what `view` says at time `t` (Unix seconds), in one
    /// transaction. Returns how many points were written.
    pub fn record(&self, view: &NodeView, t: i64) -> Result<usize, String> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let fail = |e: rusqlite::Error| format!("history: {e}");
        let tx = conn.transaction().map_err(fail)?;
        let mut written = 0;
        for reading in readings(view) {
            written += match metric(reading.metric).map(|m| m.kind) {
                Some(Kind::Step) => step(&tx, &view.name, &reading, t).map_err(fail)?,
                Some(Kind::Daily) => daily(&tx, &view.name, &reading, t).map_err(fail)?,
                None => 0,
            };
        }
        tx.commit().map_err(fail)?;
        Ok(written)
    }
}

/// Write `value` to `name` at `t` if it is the series' first or
/// moved by the threshold; 1 when written.
fn moved(
    c: &Connection,
    node: &str,
    name: &str,
    r: &Reading,
    value: i64,
    t: i64,
) -> rusqlite::Result<usize> {
    let Some(m) = metric(name) else { return Ok(0) };
    let (id, scale) = db::series(c, node, name, &r.subject, m.unit)?;
    let due =
        db::last(c, id)?.is_none_or(|last| (value - last).abs() >= threshold(m, r.total, scale));
    if due {
        db::write(c, id, t, value)?;
    }
    Ok(usize::from(due))
}

fn step(c: &Connection, node: &str, r: &Reading, t: i64) -> rusqlite::Result<usize> {
    moved(c, node, r.metric, r, r.value, t)
}

/// Fold a noisy reading into today's summary. When a new day
/// (UTC) starts, the last day's maximum and mean are written at
/// that day's noon, each only if it moved.
fn daily(c: &Connection, node: &str, r: &Reading, t: i64) -> rusqlite::Result<usize> {
    let Some(m) = metric(r.metric) else {
        return Ok(0);
    };
    let (id, _) = db::series(c, node, r.metric, &r.subject, m.unit)?;
    let today = t.div_euclid(86_400);
    let kept: Option<(i64, i64, i64, i64)> = c
        .query_row(
            "SELECT day, n, sum, max FROM daily WHERE series = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let mut written = 0;
    match kept {
        Some((day, n, sum, max)) if day == today => {
            c.execute(
                "UPDATE daily SET n = ?2, sum = ?3, max = ?4 WHERE series = ?1",
                params![id, n + 1, sum + r.value, max.max(r.value)],
            )?;
            return Ok(0);
        }
        Some((day, n, sum, max)) => {
            let noon = day * 86_400 + 43_200;
            let names = [format!("{}.max", r.metric), format!("{}.mean", r.metric)];
            written += moved(c, node, &names[0], r, max, noon)?;
            written += moved(c, node, &names[1], r, sum / n.max(1), noon)?;
        }
        None => {}
    }
    c.execute(
        "INSERT OR REPLACE INTO daily (series, day, n, sum, max) VALUES (?1, ?2, 1, ?3, ?3)",
        params![id, today, r.value],
    )?;
    Ok(written)
}
