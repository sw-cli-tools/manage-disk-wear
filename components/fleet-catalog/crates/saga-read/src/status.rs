//! The saga status reader. The file layout is agentrail's
//! (`.agentrail/saga.toml`, `.agentrail/steps/NNN-slug/step.toml`);
//! only the few fields the catalog shows are read, so newer
//! agentrail versions that add fields keep working.

use std::path::{Path, PathBuf};

use catalog_types::SagaStatus;
use serde::Deserialize;

/// The fields of `saga.toml` the catalog uses.
#[derive(Deserialize)]
struct SagaFile {
    name: String,
    status: String,
    current_step: u32,
}

/// The fields of a `step.toml` the catalog uses.
#[derive(Deserialize)]
struct StepFile {
    number: u32,
    slug: String,
    status: String,
}

/// Why a saga record could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SagaError {
    /// The file exists but could not be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// File that failed.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// The file is not the TOML this reader expects.
    #[error("cannot parse {path}: {source}")]
    Parse {
        /// File that failed.
        path: PathBuf,
        /// Underlying TOML error.
        source: Box<toml::de::Error>,
    },
}

/// Saga status of the checkout at `repo`; `Ok(None)` when it has
/// no saga (no `.agentrail/saga.toml`, as after an archive).
pub fn read(repo: &Path) -> Result<Option<SagaStatus>, SagaError> {
    let dir = repo.join(".agentrail");
    let Some(saga) = load::<SagaFile>(&dir.join("saga.toml"))? else {
        return Ok(None);
    };
    let step = current_step(&dir.join("steps"), saga.current_step);
    Ok(Some(SagaStatus {
        name: saga.name,
        status: saga.status,
        current_step: saga.current_step,
        step_slug: step.as_ref().map(|s| s.slug.clone()),
        step_status: step.map(|s| s.status),
    }))
}

/// The step record numbered `number`. When merged lanes left two
/// steps sharing the number, an in-progress one wins, then the
/// first by directory name. Unreadable step records are skipped:
/// the saga line is still worth showing without its step.
fn current_step(steps: &Path, number: u32) -> Option<StepFile> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(steps)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    let mut matches = dirs
        .iter()
        .filter_map(|d| load::<StepFile>(&d.join("step.toml")).ok().flatten())
        .filter(|s| s.number == number);
    let first = matches.next()?;
    if first.status == "in-progress" {
        return Some(first);
    }
    Some(matches.find(|s| s.status == "in-progress").unwrap_or(first))
}

/// Read and parse one TOML file; `Ok(None)` when it is absent.
fn load<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, SagaError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(SagaError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    toml::from_str(&text)
        .map(Some)
        .map_err(|source| SagaError::Parse {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}
