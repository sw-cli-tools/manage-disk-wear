//! Latest stored wear reading per drive, from the snapshot store
//! that `wearctl` writes (`snapshots/<host>-<serial>.toml`). The
//! node manager does not probe drives itself.

use std::path::Path;

use catalog_types::{DriveWear, TrendPoint};
use wear_store::series::{Series, load};

/// The latest reading of every drive of `node` in the store at
/// `store_dir`, sorted by device, plus the problems met. Series
/// of other hosts in a shared store are left out.
pub fn drive_wear(store_dir: &Path, node: &str, window_days: f64) -> (Vec<DriveWear>, Vec<String>) {
    let entries = match std::fs::read_dir(store_dir) {
        Ok(entries) => entries,
        // No directory yet means no snapshots yet: `wearctl` has
        // not run here. Same as an empty store, not a problem.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), Vec::new()),
        Err(e) => {
            let why = format!("cannot read wear snapshots {}: {e}", store_dir.display());
            return (Vec::new(), vec![why]);
        }
    };
    let mut drives = Vec::new();
    let mut problems = Vec::new();
    for path in entries.flatten().map(|e| e.path()) {
        let is_series = path.extension().is_some_and(|x| x == "toml")
            && path.file_name().is_some_and(|n| n != "index.toml");
        if !is_series {
            continue;
        }
        match load(&path) {
            Ok(Some(series)) if series.host == node => drives.extend(latest(&series, window_days)),
            Ok(_) => {}
            Err(e) => problems.push(e.to_string()),
        }
    }
    drives.sort_by(|a, b| a.device.cmp(&b.device));
    (drives, problems)
}

/// Days in a month, for rates per month.
const MONTH_DAYS: f64 = 30.44;

/// The newest sample of a series as a catalog row, with the wear
/// and write rates over the last `window_days` of its history;
/// `None` for an empty series.
pub fn latest(series: &Series, window_days: f64) -> Option<DriveWear> {
    let sample = series.samples.last()?;
    let nvme = sample.nvme.as_ref();
    let velocity = wear_forecast::velocity(series, window_days);
    let rate = velocity.as_ref().ok();
    let basis = rate.and_then(|v| v.basis).map(|basis| match basis {
        wear_forecast::velocity::Basis::Writes => "writes".to_string(),
        wear_forecast::velocity::Basis::WearReadings => "wear-readings".to_string(),
    });
    let ata = sample.ata.as_ref();
    let history = |of: fn(&wear_store::sample::NvmeSample) -> Option<f64>| {
        let points = series.samples.iter().filter_map(|s| {
            let value = of(s.nvme.as_ref()?)?;
            Some(TrendPoint {
                at: s.collected_at.clone(),
                value,
            })
        });
        crate::history::daily(points.collect())
    };
    Some(DriveWear {
        labels: Vec::new(),
        wear_history: history(|n| n.percentage_used),
        written_history: history(|n| n.data_units_written_tb),
        // A reading from before kinds were stored: NVMe fields
        // mean an NVMe drive; anything else stays unknown.
        kind: sample
            .kind
            .clone()
            .or_else(|| nvme.map(|_| "nvme-ssd".to_string())),
        power_on_hours: sample.power_on_hours,
        manufactured: sample.manufactured.clone(),
        reallocated_sectors: ata.and_then(|a| a.reallocated_sectors),
        pending_sectors: ata.and_then(|a| a.pending_sectors),
        uncorrectable_sectors: ata.and_then(|a| a.uncorrectable_sectors),
        error_log_count: ata.and_then(|a| a.error_log_count),
        unexpected: wear_forecast::anomaly::unusual(series),
        media_errors: nvme.and_then(|n| n.media_errors),
        wear_pct_per_month: rate
            .and_then(|v| v.wear_pct_per_day)
            .map(|d| d * MONTH_DAYS),
        written_tb_per_month: rate.and_then(|v| v.tb_per_day).map(|d| d * MONTH_DAYS),
        rate_days: rate.map(|v| v.span_days),
        rate_basis: basis,
        rate_unknown: velocity.err(),
        device: sample.device.clone(),
        model: sample.model.clone(),
        serial: sample.serial.clone().or_else(|| series.serial.clone()),
        collected_at: sample.collected_at.clone(),
        samples: series.samples.len() as u64,
        wear_pct: nvme.and_then(|n| n.percentage_used),
        spare_pct: nvme.and_then(|n| n.available_spare_pct),
        spare_threshold_pct: nvme.and_then(|n| n.available_spare_threshold_pct),
        written_tb: nvme.and_then(|n| n.data_units_written_tb),
        health: sample.ata.as_ref().and_then(|a| a.health.clone()),
        temperature_c: sample.temperature_c,
    })
}
