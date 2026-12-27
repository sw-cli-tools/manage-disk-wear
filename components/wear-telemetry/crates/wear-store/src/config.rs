//! Fleet and thresholds configuration: the TOML schemas that every
//! component reads, plus loaders that return typed errors.
//!
//! The example files at the repository root (`config/fleet.toml`,
//! `config/thresholds.toml`) double as test fixtures.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// Where a machine sits in the fleet (`docs/plan.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HostRole {
    /// An Arch Linux node, usually with removable storage.
    Arch,
    /// An Apple silicon machine.
    Mac,
    /// A cloud virtual machine.
    Cloud,
}

/// The kind of drive behind a device path, when known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    /// An NVMe drive.
    Nvme,
    /// An ATA drive (SATA SSD or spinning HD).
    Ata,
}

/// One node of the fleet: the host this file runs on and the
/// drives to probe there.
#[derive(Debug, Clone, Deserialize)]
pub struct FleetConfig {
    /// The host this file describes.
    pub host: HostConfig,
    /// Drives to probe on this host, in probe order.
    #[serde(default)]
    pub devices: Vec<DeviceConfig>,
}

/// Host identity and role.
#[derive(Debug, Clone, Deserialize)]
pub struct HostConfig {
    /// Stable fleet name (for example `large12`).
    pub name: String,
    /// Where this host sits in the fleet.
    pub role: HostRole,
}

/// One drive to probe, with its per-device `smartctl` arguments.
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceConfig {
    /// Device path (for example `/dev/nvme0`).
    pub path: String,
    /// Drive kind when known; unknown kinds are probed as-is.
    pub kind: Option<DeviceKind>,
    /// Extra `smartctl` arguments for this device only (bridge
    /// hints such as `-d sat`).
    #[serde(default)]
    pub extra_args: Vec<String>,
    /// When the drive was made: `YYYY`, `YYYY-MM` or
    /// `YYYY-MM-DD`, from its label or purchase record. Drives do
    /// not report it, and it is never guessed; it is what a
    /// drive's age is judged from.
    #[serde(default)]
    pub manufactured: Option<String>,
}

/// Alert and retention rules from `config/thresholds.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct ThresholdsConfig {
    /// Wear alert thresholds.
    pub wear: WearThresholds,
    /// Snapshot retention rules.
    pub prune: PruneRules,
    /// Caps for the macOS RAM disk tooling (Saga 4); optional.
    #[serde(default)]
    pub ramdisk: Option<RamdiskCaps>,
}

/// Wear alert thresholds, in percentage used.
#[derive(Debug, Clone, Deserialize)]
pub struct WearThresholds {
    /// Advisory: wear worth watching.
    pub warn_pct: f64,
    /// Urgent: schedule replacement or migration.
    pub urgent_pct: f64,
    /// Retire: stop writing to this drive.
    pub retire_pct: f64,
}

/// Snapshot retention rules.
#[derive(Debug, Clone, Deserialize)]
pub struct PruneRules {
    /// Keep at least this many samples per drive, newest kept.
    pub keep_last: u32,
    /// Drop samples older than this many days.
    pub max_age_days: u32,
}

/// Caps for the macOS RAM disk tooling (Saga 4).
#[derive(Debug, Clone, Deserialize)]
pub struct RamdiskCaps {
    /// Largest RAM disk size in GB.
    pub max_gb: u32,
}

/// Everything that can go wrong while loading configuration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file could not be read.
    #[error("failed to read {path}: {source}")]
    Io {
        /// File that failed to read.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// The file is not valid TOML or does not match the schema.
    #[error("failed to parse {path}: {source}")]
    Parse {
        /// File that failed to parse.
        path: PathBuf,
        /// Underlying TOML error.
        source: toml::de::Error,
    },
    /// The file parses but its values make no sense.
    #[error("invalid configuration in {path}: {problem}")]
    Invalid {
        /// File with the bad values.
        path: PathBuf,
        /// What is wrong with the values.
        problem: String,
    },
}

/// Load and validate `fleet.toml`.
///
/// Validation here is structural only (a named host); drive-level
/// checks happen when the probe runner consumes the devices.
pub fn load_fleet(path: &Path) -> Result<FleetConfig, ConfigError> {
    let fleet: FleetConfig = read_toml(path)?;
    if fleet.host.name.trim().is_empty() {
        return Err(ConfigError::Invalid {
            path: path.to_path_buf(),
            problem: "host.name is empty".to_owned(),
        });
    }
    let dated = |text: &str| {
        let parts: Vec<_> = text.split('-').map(str::parse::<u32>).collect();
        let in_range = |i: usize, low, high| {
            parts
                .get(i)
                .is_none_or(|p| p.as_ref().is_ok_and(|n| (low..=high).contains(n)))
        };
        (1..=3).contains(&parts.len())
            && parts[0].is_ok()
            && in_range(0, 1980, 2100)
            && in_range(1, 1, 12)
            && in_range(2, 1, 31)
    };
    let bad = fleet
        .devices
        .iter()
        .find(|d| d.manufactured.as_deref().is_some_and(|m| !dated(m)));
    if let Some(device) = bad {
        return Err(ConfigError::Invalid {
            path: path.to_path_buf(),
            problem: format!(
                "devices {}: manufactured = {:?} is not YYYY, YYYY-MM or YYYY-MM-DD",
                device.path,
                device.manufactured.as_deref().unwrap_or("")
            ),
        });
    }
    Ok(fleet)
}

/// Load and validate `thresholds.toml`.
///
/// Thresholds must be ordered (`warn <= urgent <= retire`) and the
/// prune rule must keep at least two samples, the minimum the
/// forecaster needs.
pub fn load_thresholds(path: &Path) -> Result<ThresholdsConfig, ConfigError> {
    let thresholds: ThresholdsConfig = read_toml(path)?;
    let wear = &thresholds.wear;
    if !(0.0 <= wear.warn_pct
        && wear.warn_pct <= wear.urgent_pct
        && wear.urgent_pct <= wear.retire_pct)
    {
        return Err(ConfigError::Invalid {
            path: path.to_path_buf(),
            problem: "thresholds must be ordered: warn_pct <= urgent_pct <= retire_pct".to_owned(),
        });
    }
    if thresholds.prune.keep_last < 2 {
        return Err(ConfigError::Invalid {
            path: path.to_path_buf(),
            problem: "prune.keep_last must keep at least 2 samples for forecasting".to_owned(),
        });
    }
    Ok(thresholds)
}

/// Read and parse one TOML file, mapping both failure shapes.
fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, ConfigError> {
    let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str(&raw).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    })
}
