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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HostFacts {
    /// The fleetctl build the node manager runs, named by its staged
    /// directory (`0.1.0-85a0369`); `None` from an older node manager
    /// or a build run in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// The compatibility number of the node manager's code
    /// (`self_update::version::COMPAT`); `None` from one too old to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compat: Option<u32>,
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
    /// Memory a new program could use without swapping, in bytes
    /// (Linux `MemAvailable`; not read on macOS).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_available_bytes: Option<u64>,
    /// Swap space in bytes; zero when none is set up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_total_bytes: Option<u64>,
    /// Swap in use, in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_used_bytes: Option<u64>,
    /// Load averages over 1, 5 and 15 minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<[f64; 3]>,
}

/// One point of a trend line: a value at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendPoint {
    /// When it was measured (RFC 3339).
    pub at: String,
    pub value: f64,
}

/// The history behind an indicator (STA-10), oldest first, at
/// most one point a day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trend {
    /// What the values are, as a reader would say it (`GiB
    /// free`, `% used`).
    pub unit: String,
    pub points: Vec<TrendPoint>,
}

/// One mounted file system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// GiB free over the node's stored history, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free_history: Vec<TrendPoint>,
    /// The name its owner gave it (a Linux file system label, a
    /// macOS volume name); absent when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Shown where a drive or file system has no label.
pub const NO_LABEL: &str = "*no-label*";

/// Labels as shown: joined by commas, or `*no-label*`. A name is
/// never made up for a drive that has none.
pub fn label_text(labels: &[String]) -> String {
    match labels.is_empty() {
        true => NO_LABEL.to_string(),
        false => labels.join(", "),
    }
}

/// The latest stored wear reading of one drive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DriveWear {
    /// Device path as configured for the wear probe.
    pub device: String,
    /// The labels of the file systems on this drive, as their
    /// owner named them; empty when none is known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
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
    /// Unrecovered read or write errors (NVMe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_errors: Option<u64>,
    /// Wear in percentage points per month (30.44 days), from
    /// the stored history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wear_pct_per_month: Option<f64>,
    /// Terabytes written per month, from the stored history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_tb_per_month: Option<f64>,
    /// Days of history the rates were taken over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_days: Option<f64>,
    /// What the wear rate was worked out from: `writes` (recent
    /// write rate times this drive's lifetime wear per terabyte)
    /// or `wear-readings` (the slope of the percentage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_basis: Option<String>,
    /// Why there is no rate, when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_unknown: Option<String>,
    /// What the drive is: `nvme-ssd`, `sata-ssd`, `hard-disk`;
    /// `None` when its reading does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Hours the drive has been powered on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_on_hours: Option<u64>,
    /// When the drive was made (`YYYY`, `YYYY-MM`, `YYYY-MM-DD`),
    /// as configured for it; drives do not report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufactured: Option<String>,
    /// Reallocated sectors (ATA attribute 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reallocated_sectors: Option<u64>,
    /// Sectors waiting to be remapped (ATA attribute 197).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_sectors: Option<u64>,
    /// Sectors that could not be read offline (ATA attribute 198).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncorrectable_sectors: Option<u64>,
    /// Entries in the drive's own error log (ATA).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_log_count: Option<u64>,
    /// What is unusual about the latest reading: a counter that
    /// went down, a value outside its range.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unexpected: Vec<String>,
    /// Wear used, percent, over the stored readings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wear_history: Vec<TrendPoint>,
    /// Terabytes written in total, over the stored readings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub written_history: Vec<TrendPoint>,
}

/// How an indicator stands (`docs/features.md` STA-1..8). Ordered
/// from best to worst for comparing; `Gray` is "not measured"
/// and is never counted as good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    /// Not measured.
    Gray,
    /// Good.
    Green,
    /// Attention needed.
    Yellow,
    /// Action needed.
    Red,
}

/// One measured value of a node with its level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Indicator {
    /// Which indicator: `wear-used`, `wear-rate`, `time-left`,
    /// `spare`, `drive-health`, `snapshot-age`, `free-space`,
    /// `build-output`, `reachability`, `drive-age`,
    /// `power-on-hours`, `bad-sectors`, `unexpected`,
    /// `drive-temperature`, `memory`, `swap`, `load`,
    /// `gpu-memory`, `gpu-temperature`, `model-server`,
    /// `certificate`.
    pub id: String,
    /// What it is about: a drive or a mount point.
    pub subject: String,
    /// The label of that drive or file system, `*no-label*` when
    /// it has none; absent for indicators not about storage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The indicator's name for a person.
    pub label: String,
    /// How it stands.
    pub level: Level,
    /// The measured value, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// The value as shown, or why it is not measured.
    pub text: String,
    /// The limits it was judged by, as shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<String>,
    /// When the value was measured (RFC 3339), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured_at: Option<String>,
    /// What to do about it, when it is yellow or red (STA-9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advice: Option<String>,
    /// The history behind the value, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend: Option<Trend>,
}

/// The answer of `GET /v1/status` and `fleetctl status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeStatus {
    /// Fleet name of the node.
    pub node: String,
    /// When the levels were judged (RFC 3339).
    pub generated_at: String,
    /// The worst measured level; gray only when nothing is
    /// measured.
    pub worst: Level,
    /// How many indicators stand at red.
    pub red: u32,
    /// At yellow.
    pub yellow: u32,
    /// At green.
    pub green: u32,
    /// Not measured.
    pub gray: u32,
    /// Every indicator, worst first.
    #[serde(default)]
    pub indicators: Vec<Indicator>,
}
