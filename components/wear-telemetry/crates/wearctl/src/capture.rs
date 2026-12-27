//! `wearctl capture`: probe every configured drive once and print
//! a ready-to-paste docs/<host>/wear-status.md entry. Drives that
//! cannot be read are skips reported on stderr, never fatal.

use std::path::Path;

use smart_probe::{DriveReport, normalize, usable_output};
use wear_store::config::{ConfigError, DeviceConfig, load_fleet};

/// One capture: the markdown entry plus one message per skip.
#[derive(Debug)]
pub struct Capture {
    /// `## <timestamp>` heading and one bullet per captured drive.
    pub entry: String,
    /// Why each skipped drive was skipped.
    pub skipped: Vec<String>,
}

/// Run the command. Exit 0: every drive captured; 1: some drives
/// skipped; 2: the configuration did not load.
pub fn run(config: &Path, smartctl: &Path) -> i32 {
    match render(config, smartctl, &now()) {
        Ok(capture) => {
            print!("{}", capture.entry);
            for skip in &capture.skipped {
                eprintln!("wearctl: skipped {skip}");
            }
            i32::from(!capture.skipped.is_empty())
        }
        Err(err) => {
            eprintln!("wearctl: {err}");
            2
        }
    }
}

/// Probe every device in `config` and render the entry.
pub fn render(config: &Path, smartctl: &Path, timestamp: &str) -> Result<Capture, ConfigError> {
    let fleet = load_fleet(config)?;
    let mut bullets = Vec::new();
    let mut skipped = Vec::new();
    for device in &fleet.devices {
        match probe(smartctl, device) {
            Ok(report) => bullets.push(crate::format::bullet(&report)),
            Err(why) => skipped.push(format!("{}: {why}", device.path)),
        }
    }
    Ok(Capture {
        entry: crate::format::entry(timestamp, &bullets),
        skipped,
    })
}

/// Run smartctl for one device, keeping exit-4 JSON (ISSUE-2).
pub fn probe(smartctl: &Path, device: &DeviceConfig) -> Result<DriveReport, String> {
    let raw = match smart_probe::run(smartctl, device) {
        Ok(stdout) => stdout,
        Err(err) => usable_output(&err)
            .map(str::to_owned)
            .ok_or_else(|| err.to_string())?,
    };
    let root: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("smartctl JSON did not parse: {e}"))?;
    Ok(normalize(&root, device))
}

/// Local time with its UTC offset, as docs/wear-status.md wants.
pub fn now() -> String {
    chrono::Local::now()
        .format("%Y-%m-%dT%H:%M:%S%:z")
        .to_string()
}
