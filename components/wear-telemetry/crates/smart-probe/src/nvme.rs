//! NVMe health log fields (`nvme_smart_health_information_log`).

use serde_json::Value;

use crate::report::{DriveKind, DriveReport, NvmeWear};

/// One NVMe data unit of `data_units_written` is 1000 sectors of
/// 512 bytes: 512,000 bytes = 0.000000512 TB per unit (smartctl
/// prints the same conversion in brackets).
const TB_PER_DATA_UNIT: f64 = 512_000.0 / 1e12;

/// Fill the NVMe half of `report`; each tracked field the log
/// omits is named in `unsupported` and left `None`.
pub fn apply(root: &Value, report: &mut DriveReport) {
    if report.kind != DriveKind::Nvme {
        return;
    }
    let Some(log) = root
        .get("nvme_smart_health_information_log")
        .filter(|v| v.is_object())
    else {
        report.unsupported.push("nvme.health_log".to_owned());
        return;
    };
    let wear = NvmeWear {
        percentage_used: f64_field(log, "percentage_used"),
        available_spare_pct: f64_field(log, "available_spare"),
        available_spare_threshold_pct: f64_field(log, "available_spare_threshold"),
        media_errors: u64_field(log, "media_errors"),
        data_units_written_tb: u64_field(log, "data_units_written")
            .map(|units| units as f64 * TB_PER_DATA_UNIT),
    };
    for (present, name) in [
        (wear.percentage_used.is_some(), "nvme.percentage_used"),
        (wear.available_spare_pct.is_some(), "nvme.available_spare"),
        (
            wear.available_spare_threshold_pct.is_some(),
            "nvme.available_spare_threshold",
        ),
        (wear.media_errors.is_some(), "nvme.media_errors"),
        (
            wear.data_units_written_tb.is_some(),
            "nvme.data_units_written",
        ),
    ] {
        if !present {
            report.unsupported.push(name.to_owned());
        }
    }
    report.nvme = Some(wear);
}

/// Numeric field as f64 (integer or float).
fn f64_field(log: &Value, name: &str) -> Option<f64> {
    log.get(name).and_then(Value::as_f64)
}

/// Numeric field as u64 (counter values).
fn u64_field(log: &Value, name: &str) -> Option<u64> {
    log.get(name).and_then(Value::as_u64)
}
