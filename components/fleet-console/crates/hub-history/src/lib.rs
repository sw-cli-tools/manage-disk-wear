//! The hub's history of key indicators (`docs/features.md`
//! HIS-1), kept small on purpose: a few kilobytes a day.
//!
//! A value is written only when it moved from the last recorded
//! one by its metric's threshold, or the first time it is seen;
//! an unchanged value writes nothing however long it stays. Noisy
//! values (memory, swap, load, drive temperature) are not
//! recorded raw: the hub keeps today's count, sum and maximum in
//! one overwritten row, and at the day's end writes the day's
//! maximum and mean, each only if it moved. Values are whole
//! numbers in the metric's unit (MiB, GB, tenths); percentages
//! and rates are worked out when drawing.
//!
//! Modules: `table` (the metrics and their thresholds),
//! `readings` (what a node view says, as readings), `db` (the
//! SQLite schema and writes), `record` (the recorder), `query`
//! (series for graphs, and forecasts).

pub mod db;
pub mod query;
pub mod readings;
pub mod record;
pub mod table;

pub use query::Series;
pub use readings::Reading;
pub use record::Recorder;
