//! What a node reports about itself as a machine: host header,
//! file systems, and drive wear (`docs/features.md` SYS-1..3).
//! Fields a source could not provide are `None`, never guessed.

use serde::{Deserialize, Serialize};

/// The answer of `fleetctl system` and of the node manager's
/// system endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeFacts {
    /// Fleet name of the reporting node.
    pub node: String,
    /// Role in the fleet (`arch`, `mac`, `cloud`), when configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// When these facts were collected (RFC 3339), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_at: Option<String>,
    /// Problems met while collecting (a tool missing, a store
    /// file unreadable).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// Operating system and hardware header.
    pub host: HostFacts,
    /// Mounted file systems with space.
    #[serde(default)]
    pub filesystems: Vec<FileSystem>,
    /// Latest wear reading of each drive with stored snapshots.
    #[serde(default)]
    pub drives: Vec<DriveWear>,
}

/// Operating system and hardware header of a node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostFacts {
    /// `linux` or `macos`.
    pub os: String,
    /// CPU architecture (`x86_64`, `aarch64`).
    pub arch: String,
    /// Kernel name and release as `uname -sr` prints them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kernel: Option<String>,
    /// Logical CPUs available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpus: Option<u32>,
    /// Installed memory in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<u64>,
    /// Seconds since boot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uptime_seconds: Option<u64>,
}

/// One mounted file system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSystem {
    /// Where it is mounted.
    pub mount_point: String,
    /// Device or source as the system names it.
    pub device: String,
    /// File system type (`ext4`, `apfs`, `tmpfs`), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fs_type: Option<String>,
    /// Total size in bytes.
    pub size_bytes: u64,
    /// Bytes in use.
    pub used_bytes: u64,
    /// Bytes available to ordinary users.
    pub free_bytes: u64,
}

/// The latest stored wear reading of one drive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DriveWear {
    /// Device path as configured for the wear probe.
    pub device: String,
    /// Drive model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Drive serial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    /// When the reading was taken (RFC 3339).
    pub collected_at: String,
    /// Number of readings stored for this drive.
    pub samples: u64,
    /// Percent of rated endurance consumed (NVMe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wear_pct: Option<f64>,
    /// Percent of reserve blocks left (NVMe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spare_pct: Option<f64>,
    /// Vendor alarm line for the spare (NVMe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spare_threshold_pct: Option<f64>,
    /// Terabytes written (NVMe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_tb: Option<f64>,
    /// Overall health verdict (ATA: `passed` or `failed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    /// Degrees Celsius.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_c: Option<f64>,
}
