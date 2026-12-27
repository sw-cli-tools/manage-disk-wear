//! The one normalized wear report per drive, whatever protocol the
//! drive answered with.

use serde_json::Value;
use wear_store::config::{DeviceConfig, DeviceKind};

/// Which protocol the drive answered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriveKind {
    /// NVMe health log.
    Nvme,
    /// ATA attributes (SATA SSD, spinning HD, SAT USB bridge).
    Ata,
    /// Neither recognized from the JSON nor configured.
    #[default]
    Unknown,
}

/// What the drive is made of, as far as its answer tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Media {
    /// An NVMe solid state drive.
    NvmeSsd,
    /// An ATA drive that reports a rotation rate of zero.
    SataSsd,
    /// An ATA drive that reports a rotation rate above zero.
    HardDisk,
    /// The answer does not say.
    #[default]
    Unknown,
}

impl Media {
    /// The name stored with a sample; `None` when unknown.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Media::NvmeSsd => Some("nvme-ssd"),
            Media::SataSsd => Some("sata-ssd"),
            Media::HardDisk => Some("hard-disk"),
            Media::Unknown => None,
        }
    }
}

/// NVMe health log fields. A field the log omits stays `None` and
/// is named in `DriveReport.unsupported` -- never guessed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NvmeWear {
    /// `percentage_used`: percent of rated endurance consumed.
    pub percentage_used: Option<f64>,
    /// `available_spare`, percent of reserve blocks left.
    pub available_spare_pct: Option<f64>,
    /// `available_spare_threshold`, the vendor's alarm line.
    pub available_spare_threshold_pct: Option<f64>,
    /// `media_errors`: unrecovered read/write errors.
    pub media_errors: Option<u64>,
    /// `data_units_written` converted to terabytes (one unit is
    /// 1000 x 512 bytes = 512,000 bytes).
    pub data_units_written_tb: Option<f64>,
}

/// ATA attribute subset tracked for spinning HDs and SATA SSDs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AtaWear {
    /// `smart_status` verdict: "passed" or "failed".
    pub health: Option<String>,
    /// Attribute 5: reallocated sector count.
    pub reallocated_sectors: Option<u64>,
    /// Attribute 197: current pending sectors.
    pub pending_sectors: Option<u64>,
    /// Attribute 198: offline uncorrectable sectors.
    pub uncorrectable_sectors: Option<u64>,
    /// `ata_smart_error_log` count.
    pub error_log_count: Option<u64>,
}

/// The one report per drive the store and forecaster consume.
#[derive(Debug, Clone, Default)]
pub struct DriveReport {
    /// Device path from the fleet configuration.
    pub device: String,
    /// Protocol the drive answered with.
    pub kind: DriveKind,
    pub model: Option<String>,
    pub serial: Option<String>,
    /// Current temperature in degrees Celsius.
    pub temperature_c: Option<f64>,
    /// What the drive is made of.
    pub media: Media,
    /// `rotation_rate` in rpm; zero for a solid state drive.
    pub rotation_rpm: Option<u64>,
    /// `power_on_time.hours`.
    pub power_on_hours: Option<u64>,
    /// NVMe health fields, when the drive speaks NVMe.
    pub nvme: Option<NvmeWear>,
    /// ATA attribute fields, when the drive speaks ATA.
    pub ata: Option<AtaWear>,
    /// Tracked fields the drive did not report, named explicitly
    /// so gaps stay visible instead of silently zero.
    pub unsupported: Vec<String>,
}

/// Normalize one `smartctl -x -j` document for one configured
/// device. Malformed or hostile JSON yields a report with unset
/// fields plus `unsupported` names, never a panic.
pub fn normalize(root: &Value, device: &DeviceConfig) -> DriveReport {
    let kind = match root
        .get("device")
        .and_then(|d| d.get("type"))
        .and_then(Value::as_str)
    {
        Some("nvme") => DriveKind::Nvme,
        Some("ata" | "sat") => DriveKind::Ata,
        _ => match device.kind {
            Some(DeviceKind::Nvme) => DriveKind::Nvme,
            Some(DeviceKind::Ata) => DriveKind::Ata,
            None => DriveKind::Unknown,
        },
    };
    let rotation_rpm = root.get("rotation_rate").and_then(Value::as_u64);
    let media = match (kind, rotation_rpm) {
        (DriveKind::Nvme, _) => Media::NvmeSsd,
        (DriveKind::Ata, Some(0)) => Media::SataSsd,
        (DriveKind::Ata, Some(_)) => Media::HardDisk,
        _ => Media::Unknown,
    };
    let mut report = DriveReport {
        device: device.path.clone(),
        kind,
        media,
        rotation_rpm,
        power_on_hours: root
            .get("power_on_time")
            .and_then(|t| t.get("hours"))
            .and_then(Value::as_u64),
        model: text(root.get("model_name")),
        serial: text(root.get("serial_number")),
        temperature_c: root
            .get("temperature")
            .and_then(|t| t.get("current"))
            .and_then(Value::as_f64),
        ..DriveReport::default()
    };
    crate::nvme::apply(root, &mut report);
    crate::ata::apply(root, &mut report);
    report
}

/// JSON string field or None (wrong types are simply absent).
fn text(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}
