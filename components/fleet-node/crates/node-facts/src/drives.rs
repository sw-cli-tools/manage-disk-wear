//! Latest stored wear reading per drive, from the snapshot store
//! that `wearctl` writes (`snapshots/<host>-<serial>.toml`). The
//! node manager does not probe drives itself.

use std::path::Path;

use catalog_types::DriveWear;
use wear_store::series::{Series, load};

/// The latest reading of every drive of `node` in the store at
/// `store_dir`, sorted by device, plus the problems met. Series
/// of other hosts in a shared store are left out.
pub fn drive_wear(store_dir: &Path, node: &str) -> (Vec<DriveWear>, Vec<String>) {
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
            Ok(Some(series)) if series.host == node => drives.extend(latest(&series)),
            Ok(_) => {}
            Err(e) => problems.push(e.to_string()),
        }
    }
    drives.sort_by(|a, b| a.device.cmp(&b.device));
    (drives, problems)
}

/// The newest sample of a series as a catalog row; `None` for an
/// empty series.
pub fn latest(series: &Series) -> Option<DriveWear> {
    let sample = series.samples.last()?;
    let nvme = sample.nvme.as_ref();
    Some(DriveWear {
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
