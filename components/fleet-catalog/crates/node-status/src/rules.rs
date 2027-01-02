//! The thresholds the indicators are judged by: built-in
//! defaults, a node's thresholds file over them, and overrides
//! per drive or mount point over both (`docs/features.md`
//! STA-5). A file that does not parse, or names a key that does
//! not exist, is an error with its line; nothing is ignored.

use std::path::Path;

use serde::Deserialize;

/// The built-in thresholds, in the form of a thresholds file.
pub const DEFAULTS: &str = include_str!("defaults.toml");

/// Where yellow and red start. Red above yellow: higher is
/// worse. Red below yellow: lower is worse.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// Where yellow starts.
    pub yellow: f64,
    /// Where red starts.
    pub red: f64,
}

/// The limits of one drive's indicators; `None` falls back.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriveRules {
    /// Only on this node, when given.
    #[serde(default)]
    pub node: Option<String>,
    /// Only the drive with this serial, when given.
    #[serde(default)]
    pub serial: Option<String>,
    /// Only the drive at this device path, when given.
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub wear_used: Option<Limits>,
    #[serde(default)]
    pub wear_rate: Option<Limits>,
    #[serde(default)]
    pub time_left: Option<Limits>,
    #[serde(default)]
    pub spare: Option<Limits>,
    #[serde(default)]
    pub snapshot_age: Option<Limits>,
    #[serde(default)]
    pub service_life: Option<Limits>,
    #[serde(default)]
    pub power_on_hours: Option<Limits>,
    #[serde(default)]
    pub bad_sectors: Option<Limits>,
    #[serde(default)]
    pub temperature: Option<Limits>,
}

/// The `[service_life]` table: years, by what the drive is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceLife {
    #[serde(default)]
    pub hard_disk: Option<Limits>,
    #[serde(default)]
    pub ssd: Option<Limits>,
    /// Drives whose kind is not known.
    #[serde(default)]
    pub other: Option<Limits>,
}

/// The free-space limits of a file system; `None` falls back.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpaceRules {
    /// Only on this node, when given (overrides only).
    #[serde(default)]
    pub node: Option<String>,
    /// The mount point an override is for.
    #[serde(default)]
    pub mount_point: Option<String>,
    /// Leave this file system out of the status (overrides only).
    #[serde(default)]
    pub ignore: bool,
    #[serde(default)]
    pub yellow_pct: Option<f64>,
    #[serde(default)]
    pub red_pct: Option<f64>,
    #[serde(default)]
    pub yellow_gib: Option<f64>,
    #[serde(default)]
    pub red_gib: Option<f64>,
    #[serde(default)]
    pub yellow_build_pct: Option<f64>,
    #[serde(default)]
    pub red_build_pct: Option<f64>,
}

/// The `[reachability]` table: how long a node may be silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    /// Minutes offline at which yellow starts.
    #[serde(default)]
    pub yellow_minutes: Option<f64>,
    /// Minutes offline at which red starts.
    #[serde(default)]
    pub red_minutes: Option<f64>,
    /// Nodes whose being offline is ordinary.
    #[serde(default)]
    pub expected_offline: Vec<String>,
}

/// The `[space]` table.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    /// The root file system.
    #[serde(default)]
    pub root: SpaceRules,
    /// Every other file system.
    #[serde(default)]
    pub other: SpaceRules,
}

/// One thresholds file.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesFile {
    /// Limits of every drive.
    #[serde(default)]
    pub wear_used: Option<Limits>,
    #[serde(default)]
    pub wear_rate: Option<Limits>,
    #[serde(default)]
    pub time_left: Option<Limits>,
    #[serde(default)]
    pub spare: Option<Limits>,
    #[serde(default)]
    pub snapshot_age: Option<Limits>,
    #[serde(default)]
    pub service_life: ServiceLife,
    #[serde(default)]
    pub power_on_hours: Option<Limits>,
    #[serde(default)]
    pub bad_sectors: Option<Limits>,
    /// Drive temperature, degrees Celsius.
    #[serde(default)]
    pub temperature: Option<Limits>,
    /// Memory available, percent of installed.
    #[serde(default)]
    pub memory: Option<Limits>,
    /// Swap in use, percent of swap space.
    #[serde(default)]
    pub swap: Option<Limits>,
    /// Load per CPU: yellow by the 1-minute average, red by the
    /// 15-minute one.
    #[serde(default)]
    pub load: Option<Limits>,
    /// GPU memory free, percent.
    #[serde(default)]
    pub gpu_memory: Option<Limits>,
    /// GPU temperature, degrees Celsius.
    #[serde(default)]
    pub gpu_temperature: Option<Limits>,
    /// Days until the node's TLS certificate expires.
    #[serde(default)]
    pub certificate: Option<Limits>,
    #[serde(default)]
    pub space: Space,
    #[serde(default)]
    pub reachability: Reach,
    /// Overrides per drive; a later one wins.
    #[serde(default)]
    pub drive: Vec<DriveRules>,
    /// Overrides per mount point; a later one wins.
    #[serde(default)]
    pub filesystem: Vec<SpaceRules>,
}

/// The limits one drive is judged by, all resolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriveLimits {
    pub wear_used: Limits,
    pub wear_rate: Limits,
    pub time_left: Limits,
    pub spare: Limits,
    pub snapshot_age: Limits,
    /// Years since the drive was made.
    pub service_life: Limits,
    pub power_on_hours: Limits,
    pub bad_sectors: Limits,
    pub temperature: Limits,
}

/// The limits one file system is judged by, all resolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpaceLimits {
    /// Left out of the status.
    pub ignore: bool,
    /// Free percent: yellow and red (lower is worse).
    pub pct: Limits,
    /// Free GiB: yellow and red (lower is worse).
    pub gib: Limits,
    /// Build output as percent of used space (higher is worse).
    pub build: Limits,
}

/// The thresholds in force: a node's file over the defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// The node's thresholds file; empty without one.
    pub own: RulesFile,
    /// The built-in defaults.
    pub builtin: RulesFile,
}

/// Parse a thresholds file. `name` is how errors call it.
pub fn parse(text: &str, name: &str) -> Result<RulesFile, String> {
    let file: RulesFile = toml::from_str(text).map_err(|e| format!("{name}: {e}"))?;
    let unbounded = file.filesystem.iter().position(|f| f.mount_point.is_none());
    match unbounded {
        Some(i) => Err(format!(
            "{name}: [[filesystem]] number {} has no mount_point",
            i + 1
        )),
        None => Ok(file),
    }
}

/// The thresholds of a node: the defaults, under the file at
/// `path` when there is one.
pub fn load(path: Option<&Path>) -> Result<Rules, String> {
    let builtin = parse(DEFAULTS, "built-in thresholds")?;
    let own = match path {
        Some(path) => {
            let name = path.display().to_string();
            let text = std::fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
            parse(&text, &name)?
        }
        None => RulesFile::default(),
    };
    Ok(Rules { own, builtin })
}

impl Rules {
    /// The limits for the drive with `serial` at `device` on
    /// `node`, of `kind` (`nvme-ssd`, `sata-ssd`, `hard-disk`, or
    /// unknown), which picks its service life: the last matching override that sets a limit, then
    /// the node's file, then the defaults.
    pub fn drive(
        &self,
        node: &str,
        serial: Option<&str>,
        device: &str,
        kind: Option<&str>,
    ) -> DriveLimits {
        let fits = |rule: &&DriveRules| {
            rule.node.as_deref().is_none_or(|n| n == node)
                && rule.serial.as_deref().is_none_or(|s| Some(s) == serial)
                && rule.device.as_deref().is_none_or(|d| d == device)
        };
        let over: Vec<&DriveRules> = self.own.drive.iter().rev().filter(fits).collect();
        let pick = |of_rule: fn(&DriveRules) -> Option<Limits>,
                    of_file: fn(&RulesFile) -> Option<Limits>| {
            over.iter()
                .find_map(|rule| of_rule(rule))
                .or(of_file(&self.own))
                .or(of_file(&self.builtin))
                .unwrap_or(Limits {
                    yellow: f64::NAN,
                    red: f64::NAN,
                })
        };
        DriveLimits {
            wear_used: pick(|r| r.wear_used, |t| t.wear_used),
            wear_rate: pick(|r| r.wear_rate, |t| t.wear_rate),
            time_left: pick(|r| r.time_left, |t| t.time_left),
            spare: pick(|r| r.spare, |t| t.spare),
            snapshot_age: pick(|r| r.snapshot_age, |t| t.snapshot_age),
            service_life: match kind {
                Some("hard-disk") => pick(|r| r.service_life, |t| t.service_life.hard_disk),
                Some("nvme-ssd" | "sata-ssd") => pick(|r| r.service_life, |t| t.service_life.ssd),
                _ => pick(|r| r.service_life, |t| t.service_life.other),
            },
            power_on_hours: pick(|r| r.power_on_hours, |t| t.power_on_hours),
            bad_sectors: pick(|r| r.bad_sectors, |t| t.bad_sectors),
            temperature: pick(|r| r.temperature, |t| t.temperature),
        }
    }

    /// The limits for the file system at `mount_point` on `node`;
    /// `root` says which default table applies.
    pub fn space(&self, node: &str, mount_point: &str, root: bool) -> SpaceLimits {
        let fits = |rule: &&SpaceRules| {
            rule.node.as_deref().is_none_or(|n| n == node)
                && rule.mount_point.as_deref() == Some(mount_point)
        };
        let over: Vec<&SpaceRules> = self.own.filesystem.iter().rev().filter(fits).collect();
        let table = |file: &RulesFile| {
            if root {
                file.space.root.clone()
            } else {
                file.space.other.clone()
            }
        };
        let (own, builtin) = (table(&self.own), table(&self.builtin));
        let pick = |of: fn(&SpaceRules) -> Option<f64>| {
            over.iter()
                .find_map(|rule| of(rule))
                .or(of(&own))
                .or(of(&builtin))
                .unwrap_or(f64::NAN)
        };
        SpaceLimits {
            ignore: over.iter().any(|rule| rule.ignore),
            pct: Limits {
                yellow: pick(|r| r.yellow_pct),
                red: pick(|r| r.red_pct),
            },
            gib: Limits {
                yellow: pick(|r| r.yellow_gib),
                red: pick(|r| r.red_gib),
            },
            build: Limits {
                yellow: pick(|r| r.yellow_build_pct),
                red: pick(|r| r.red_build_pct),
            },
        }
    }

    /// How long `node` may be silent, in minutes, and whether its
    /// being offline is ordinary.
    pub fn reach(&self, node: &str) -> (Limits, bool) {
        let (own, builtin) = (&self.own.reachability, &self.builtin.reachability);
        let limits = Limits {
            yellow: own
                .yellow_minutes
                .or(builtin.yellow_minutes)
                .unwrap_or(f64::NAN),
            red: own.red_minutes.or(builtin.red_minutes).unwrap_or(f64::NAN),
        };
        let expected = own.expected_offline.iter().any(|name| name == node);
        (limits, expected)
    }
}
