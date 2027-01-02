//! One stored wear sample: the TOML shape of a single `smartctl`
//! reading for one drive.

use serde::{Deserialize, Serialize};

use crate::series::StoreError;

/// NVMe wear fields as stored. Absent fields stay `None`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NvmeSample {
    /// Percent of rated endurance consumed.
    #[serde(default)]
    pub percentage_used: Option<f64>,
    /// Percent of reserve blocks left.
    #[serde(default)]
    pub available_spare_pct: Option<f64>,
    /// Vendor alarm line for the spare.
    #[serde(default)]
    pub available_spare_threshold_pct: Option<f64>,
    /// Unrecovered read/write errors.
    #[serde(default)]
    pub media_errors: Option<u64>,
    /// Terabytes written to the drive.
    #[serde(default)]
    pub data_units_written_tb: Option<f64>,
}

/// ATA wear fields as stored. Absent fields stay `None`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AtaSample {
    /// "passed" or "failed".
    #[serde(default)]
    pub health: Option<String>,
    #[serde(default)]
    pub reallocated_sectors: Option<u64>,
    #[serde(default)]
    pub pending_sectors: Option<u64>,
    #[serde(default)]
    pub uncorrectable_sectors: Option<u64>,
    #[serde(default)]
    pub error_log_count: Option<u64>,
}

/// One timestamped reading of one drive on one host.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    /// RFC 3339 timestamp with the machine's UTC offset.
    pub collected_at: String,
    /// Fleet host name.
    pub host: String,
    /// Device path as configured.
    pub device: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub serial: Option<String>,
    /// Degrees Celsius.
    #[serde(default)]
    pub temperature_c: Option<f64>,
    /// What the drive is: `nvme-ssd`, `sata-ssd`, `hard-disk`;
    /// absent when its answer did not say, or it gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Hours the drive has been powered on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_on_hours: Option<u64>,
    /// When the drive was made (`YYYY`, `YYYY-MM` or
    /// `YYYY-MM-DD`), as configured for it: drives do not report
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufactured: Option<String>,
    /// NVMe fields when the drive speaks NVMe.
    #[serde(default)]
    pub nvme: Option<NvmeSample>,
    /// ATA fields when the drive speaks ATA.
    #[serde(default)]
    pub ata: Option<AtaSample>,
}

impl Sample {
    /// Build a sample, validating the timestamp as RFC 3339 so a
    /// malformed stamp is a typed error at the boundary, not a
    /// surprise during forecasting.
    pub fn new(
        collected_at: &str,
        host: impl Into<String>,
        device: impl Into<String>,
    ) -> Result<Self, StoreError> {
        let err = match chrono::DateTime::parse_from_rfc3339(collected_at) {
            Ok(_) => {
                return Ok(Self {
                    collected_at: collected_at.to_owned(),
                    host: host.into(),
                    device: device.into(),
                    ..Sample::default()
                });
            }
            Err(e) => e,
        };
        Err(StoreError::BadTimestamp {
            text: collected_at.to_owned(),
            detail: err.to_string(),
        })
    }

    /// Builder: set the serial.
    pub fn serial_with(mut self, serial: impl Into<String>) -> Self {
        self.serial = Some(serial.into());
        self
    }

    /// Builder: set the model.
    pub fn model_with(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Builder: set the temperature.
    pub fn temperature_with(mut self, celsius: f64) -> Self {
        self.temperature_c = Some(celsius);
        self
    }

    /// The series key this sample belongs to: `<host>-<serial>`,
    /// falling back to the sanitized device path when the drive
    /// reports no serial.
    pub fn key(&self) -> String {
        match self.serial.as_deref().map(str::trim) {
            Some(s) if !s.is_empty() => format!("{}-{}", self.host, s),
            _ => format!("{}-{}", self.host, self.device.replace('/', "_")),
        }
    }
}
