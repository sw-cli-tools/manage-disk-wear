//! The SQLite file: schema, series, and point writes.
//!
//! `series` names what a line is (about 100 rows); `ticks` holds
//! one row per moment anything changed; `points` joins the two
//! with the value, keyed (series, tick) without a rowid; `daily`
//! holds one overwritten row per noisy series (today's count, sum
//! and maximum), so it never grows.

use rusqlite::{Connection, OptionalExtension, params};

/// Most points one series may write in a day before its threshold
/// is doubled.
pub const BURST: i64 = 50;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS series (
  id INTEGER PRIMARY KEY, node TEXT NOT NULL, metric TEXT NOT NULL,
  subject TEXT NOT NULL, unit TEXT NOT NULL, scale INTEGER NOT NULL DEFAULT 1,
  scaled_at INTEGER NOT NULL DEFAULT 0,
  UNIQUE (node, metric, subject));
CREATE TABLE IF NOT EXISTS ticks (id INTEGER PRIMARY KEY, t INTEGER NOT NULL UNIQUE);
CREATE TABLE IF NOT EXISTS points (
  series INTEGER NOT NULL, tick INTEGER NOT NULL, value INTEGER NOT NULL,
  PRIMARY KEY (series, tick)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS daily (
  series INTEGER PRIMARY KEY, day INTEGER NOT NULL, n INTEGER NOT NULL,
  sum INTEGER NOT NULL, max INTEGER NOT NULL);
";

/// Open (or create) the history file.
pub fn open(path: &std::path::Path) -> Result<Connection, String> {
    let fail = |e: rusqlite::Error| format!("history {}: {e}", path.display());
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("history {}: {e}", dir.display()))?;
    }
    let conn = Connection::open(path).map_err(fail)?;
    conn.execute_batch(SCHEMA).map_err(fail)?;
    Ok(conn)
}

/// The id and threshold scale of a series, made on first use.
pub fn series(
    c: &Connection,
    node: &str,
    metric: &str,
    subject: &str,
    unit: &str,
) -> rusqlite::Result<(i64, i64)> {
    c.execute(
        "INSERT OR IGNORE INTO series (node, metric, subject, unit) VALUES (?1, ?2, ?3, ?4)",
        params![node, metric, subject, unit],
    )?;
    c.query_row(
        "SELECT id, scale FROM series WHERE node = ?1 AND metric = ?2 AND subject = ?3",
        params![node, metric, subject],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

/// The series' last recorded value.
pub fn last(c: &Connection, series: i64) -> rusqlite::Result<Option<i64>> {
    c.query_row(
        "SELECT p.value FROM points p JOIN ticks k ON k.id = p.tick
         WHERE p.series = ?1 ORDER BY k.t DESC LIMIT 1",
        params![series],
        |row| row.get(0),
    )
    .optional()
}

/// Write one point at time `t` (Unix seconds). A series that has
/// now written more than `BURST` points in a day has its
/// threshold doubled, with a warning on stderr.
pub fn write(c: &Connection, series: i64, t: i64, value: i64) -> rusqlite::Result<()> {
    c.execute("INSERT OR IGNORE INTO ticks (t) VALUES (?1)", params![t])?;
    let tick: i64 = c.query_row("SELECT id FROM ticks WHERE t = ?1", params![t], |row| {
        row.get(0)
    })?;
    c.execute(
        "INSERT OR REPLACE INTO points (series, tick, value) VALUES (?1, ?2, ?3)",
        params![series, tick, value],
    )?;
    let recent: i64 = c.query_row(
        "SELECT count(*) FROM points p JOIN ticks k ON k.id = p.tick
         WHERE p.series = ?1 AND k.t > max(?2, (SELECT scaled_at FROM series WHERE id = ?1))",
        params![series, t - 86_400],
        |row| row.get(0),
    )?;
    if recent > BURST {
        // Count again from now, so the next doubling needs another burst.
        c.execute(
            "UPDATE series SET scale = scale * 2, scaled_at = ?2 WHERE id = ?1",
            params![series, t],
        )?;
        eprintln!(
            "fleetctl: history series {series} wrote over {BURST} points in a day; its threshold is doubled"
        );
    }
    Ok(())
}
