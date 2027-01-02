//! `wearctl snapshot`: probe every configured drive once and
//! append one sample per drive to the snapshot store, the history
//! that wear rates and the fleet console's status are worked out
//! from. A drive that cannot be read is a skip, never fatal; one
//! with a configured manufacture date is still stored, without
//! S.M.A.R.T. fields, so its age can be judged.

use std::path::Path;

use smart_probe::DriveReport;
use wear_store::config::{ConfigError, DeviceConfig, load_fleet};
use wear_store::sample::{AtaSample, NvmeSample, Sample};

/// What one snapshot did.
#[derive(Debug, Default)]
pub struct Stored {
    /// One line per sample written: device and series file.
    pub written: Vec<String>,
    /// Why each skipped drive was skipped.
    pub skipped: Vec<String>,
}

/// Run the command. Exit 0: every drive stored with its reading;
/// 1: some were skipped or stored without one; 2: the
/// configuration did not load.
pub fn run(config: &Path, smartctl: &Path, store: &Path) -> i32 {
    match snapshot(config, smartctl, store, &crate::capture::now()) {
        Ok(stored) => {
            stored.written.iter().for_each(|line| println!("{line}"));
            for skip in &stored.skipped {
                eprintln!("wearctl: {skip}");
            }
            i32::from(!stored.skipped.is_empty())
        }
        Err(err) => {
            eprintln!("wearctl: {err}");
            2
        }
    }
}

/// Probe every device in `config` and append its sample, taken at
/// `timestamp` (RFC 3339), to its series under `store`.
pub fn snapshot(
    config: &Path,
    smartctl: &Path,
    store: &Path,
    timestamp: &str,
) -> Result<Stored, ConfigError> {
    let fleet = load_fleet(config)?;
    let mut stored = Stored::default();
    for device in &fleet.devices {
        let probed = crate::capture::probe(smartctl, device);
        let unread = probed.as_ref().err().cloned();
        if let (Some(why), None) = (&unread, &device.manufactured) {
            stored
                .skipped
                .push(format!("skipped {}: {why}", device.path));
            continue;
        }
        let report = probed.unwrap_or_else(|_| DriveReport {
            device: device.path.clone(),
            ..DriveReport::default()
        });
        let sample = sample_of(&report, &fleet.host.name, device, timestamp);
        let file = store.join(format!("{}.toml", sample.key()));
        let made = std::fs::create_dir_all(store).map_err(|e| e.to_string());
        let appended = made
            .and_then(|()| wear_store::series::append(&file, &sample).map_err(|e| e.to_string()));
        match (appended, unread) {
            (Ok(count), None) => {
                let line = format!("{}: reading {count} in {}", device.path, file.display());
                stored.written.push(line);
            }
            (Ok(_), Some(why)) => {
                let line = format!("{}: stored without S.M.A.R.T. fields ({why})", device.path);
                stored.skipped.push(line);
            }
            (Err(why), _) => stored
                .skipped
                .push(format!("not stored {}: {why}", device.path)),
        }
    }
    Ok(stored)
}

/// The stored form of one drive report.
pub fn sample_of(
    report: &DriveReport,
    host: &str,
    device: &DeviceConfig,
    timestamp: &str,
) -> Sample {
    Sample {
        collected_at: timestamp.to_owned(),
        host: host.to_owned(),
        device: report.device.clone(),
        model: report.model.clone(),
        serial: report.serial.clone(),
        temperature_c: report.temperature_c,
        kind: report.media.name().map(str::to_owned),
        power_on_hours: report.power_on_hours,
        manufactured: device.manufactured.clone(),
        nvme: report.nvme.as_ref().map(|n| NvmeSample {
            percentage_used: n.percentage_used,
            available_spare_pct: n.available_spare_pct,
            available_spare_threshold_pct: n.available_spare_threshold_pct,
            media_errors: n.media_errors,
            data_units_written_tb: n.data_units_written_tb,
        }),
        ata: report.ata.as_ref().map(|a| AtaSample {
            health: a.health.clone(),
            reallocated_sectors: a.reallocated_sectors,
            pending_sectors: a.pending_sectors,
            uncorrectable_sectors: a.uncorrectable_sectors,
            error_log_count: a.error_log_count,
        }),
    }
}
