//! The compact store index: one row per drive series with its
//! latest timestamp and sample count, for quick fleet views
//! without opening every series file. Lives at
//! `snapshots/index.toml`.

use std::fs::{File, OpenOptions};
use std::path::Path;

use fs2::FileExt;
use serde::{Deserialize, Serialize};

use crate::series::StoreError;

/// One row of the index; `key` is the series key
/// (`<host>-<serial>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The series key this row summarizes.
    pub key: String,
    /// Latest sample timestamp in the series (RFC 3339).
    pub latest: String,
    /// Number of samples in the series.
    pub count: u64,
}

/// The index document.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Document {
    #[serde(default, rename = "drive")]
    drives: Vec<Entry>,
}

/// Read every index row; a missing index file means an empty
/// fleet.
pub fn load(store_dir: &Path) -> Result<Vec<Entry>, StoreError> {
    let path = store_dir.join("index.toml");
    let doc = read_doc(&path)?;
    Ok(doc.drives)
}

/// Upsert one row under the index lock: existing rows for the key
/// are replaced (latest + count), new keys are appended.
pub fn record(store_dir: &Path, entry: Entry) -> Result<(), StoreError> {
    let path = store_dir.join("index.toml");
    let _lock = lock_index(&path)?;
    let mut doc = read_doc(&path)?;
    match doc.drives.iter_mut().find(|row| row.key == entry.key) {
        Some(row) => {
            row.latest = entry.latest;
            row.count = entry.count;
        }
        None => doc.drives.push(entry),
    }
    write_doc(&path, &doc)
}

/// Read the index document; a missing file is an empty document.
fn read_doc(path: &Path) -> Result<Document, StoreError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Document::default()),
        Err(source) => {
            return Err(StoreError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    toml::from_str(&text).map_err(|source| StoreError::Parse {
        path: path.to_path_buf(),
        source,
    })
}

/// Serialize and atomically replace the index file.
fn write_doc(path: &Path, doc: &Document) -> Result<(), StoreError> {
    let text = toml::to_string_pretty(doc).map_err(|source| StoreError::Serialize {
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

/// Exclusive flock on the sidecar `.lock` file; held while the
/// returned file is alive.
fn lock_index(path: &Path) -> Result<File, StoreError> {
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
