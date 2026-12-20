//! Append-only per-drive series: `snapshots/<host>-<serial>.toml`.
//! One file holds the drive's facts plus an ordered `[[samples]]`
//! list. Appends and prunes take an exclusive lock on a sidecar
//! `.lock` file so concurrent writers serialize; writes land via
//! temp-plus-rename so a reader never sees a torn file.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use fs2::FileExt;
use serde::{Deserialize, Serialize};

use crate::config::PruneRules;
use crate::sample::Sample;

/// Everything storage can fail with; no panics, no silent
/// overwrites.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// A file could not be read.
    #[error("failed to read {path}: {source}")]
    Read {
        /// File that failed to read.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// A file could not be written or renamed into place.
    #[error("failed to write {path}: {source}")]
    Write {
        /// File that failed to write.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// A file is not valid TOML for its schema.
    #[error("failed to parse {path}: {source}")]
    Parse {
        /// File that failed to parse.
        path: PathBuf,
        /// Underlying TOML error.
        source: toml::de::Error,
    },
    /// A value could not be serialized to TOML.
    #[error("failed to serialize {path}: {source}")]
    Serialize {
        /// File that failed to serialize.
        path: PathBuf,
        /// Underlying TOML error.
        source: toml::ser::Error,
    },
    /// The per-series lock could not be taken.
    #[error("failed to lock {path}: {source}")]
    Lock {
        /// Lock file that failed.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// A timestamp was not RFC 3339.
    #[error("collected_at is not RFC 3339: {text} ({detail})")]
    BadTimestamp {
        /// The offending timestamp text.
        text: String,
        /// What the parser said.
        detail: String,
    },
}

/// One drive's stored history: header facts plus the ordered
/// sample list (append-only; never reordered by the store).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Series {
    /// Fleet host name, filled from the first sample.
    #[serde(default)]
    pub host: String,
    /// Device path, filled from the first sample.
    #[serde(default)]
    pub device: String,
    /// Drive serial, filled from the first sample.
    #[serde(default)]
    pub serial: Option<String>,
    /// Oldest first.
    #[serde(default)]
    pub samples: Vec<Sample>,
}

/// Load a series; `None` when the file does not exist yet.
pub fn load(path: &Path) -> Result<Option<Series>, StoreError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(StoreError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let series: Series = toml::from_str(&text).map_err(|source| StoreError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(Some(series))
}

/// Append one sample under the exclusive lock; returns the new
/// total sample count. The series header is filled from the first
/// sample; the sample itself was timestamp-validated by
/// `Sample::new` before it got here.
pub fn append(path: &Path, sample: &Sample) -> Result<usize, StoreError> {
    // Defense in depth: `Sample::new` validates, but the store
    // must not silently store an unparseable stamp either.
    if let Err(e) = DateTime::parse_from_rfc3339(&sample.collected_at) {
        return Err(StoreError::BadTimestamp {
            text: sample.collected_at.clone(),
            detail: e.to_string(),
        });
    }
    let _lock = lock_series(path)?;
    let mut series = load(path)?.unwrap_or_default();
    if series.host.is_empty() {
        series.host = sample.host.clone();
    }
    if series.device.is_empty() {
        series.device = sample.device.clone();
    }
    if series.serial.is_none() {
        series.serial = sample.serial.clone();
    }
    series.samples.push(sample.clone());
    write_series(path, &series)?;
    Ok(series.samples.len())
}

/// Drop samples beyond the configured count or older than the
/// configured age, always keeping the two most recent samples so
/// forecasting keeps working. Samples with unparseable timestamps
/// are kept -- their age is unknown, and nothing is dropped
/// silently. Returns (kept, removed).
pub fn prune(
    path: &Path,
    rules: &PruneRules,
    now: DateTime<Utc>,
) -> Result<(usize, usize), StoreError> {
    let _lock = lock_series(path)?;
    let Some(mut series) = load(path)? else {
        return Ok((0, 0));
    };
    let len = series.samples.len();
    if len == 0 {
        return Ok((0, 0));
    }
    let mut keep = vec![false; len];
    let floor = len.saturating_sub(2);
    for (slot, sample) in series.samples.iter().enumerate() {
        // The two most recent always survive, whatever their age.
        if slot >= floor {
            keep[slot] = true;
            continue;
        }
        let in_count_window = slot + rules.keep_last as usize >= len;
        let Ok(t) = DateTime::parse_from_rfc3339(&sample.collected_at) else {
            // Unknown age is kept, never dropped silently.
            keep[slot] = true;
            continue;
        };
        let age_ok = now.signed_duration_since(t.with_timezone(&Utc)).num_days()
            <= i64::from(rules.max_age_days);
        keep[slot] = in_count_window && age_ok;
    }
    let kept = keep.iter().filter(|k| **k).count();
    if kept == len {
        return Ok((len, 0));
    }
    let mut slot = 0usize;
    series.samples.retain(|_| {
        let keep_this = keep[slot];
        slot += 1;
        keep_this
    });
    write_series(path, &series)?;
    Ok((kept, len - kept))
}

/// Exclusive flock on the sidecar `.lock` file for `path`; the
/// lock holds while the returned file is alive.
fn lock_series(path: &Path) -> Result<File, StoreError> {
    let lock_path = path.with_extension("lock");
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|source| StoreError::Lock {
            path: lock_path.clone(),
            source,
        })?;
    file.lock_exclusive().map_err(|source| StoreError::Lock {
        path: lock_path,
        source,
    })?;
    Ok(file)
}

/// Serialize and atomically replace the series file (temp file in
/// the same directory, then rename).
fn write_series(path: &Path, series: &Series) -> Result<(), StoreError> {
    let text = toml::to_string_pretty(series).map_err(|source| StoreError::Serialize {
        path: path.to_path_buf(),
        source,
    })?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|source| StoreError::Write {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, path).map_err(|source| StoreError::Write {
        path: path.to_path_buf(),
        source,
    })
}
