//! ATA attribute and status fields for SATA SSDs, spinning HDs,
//! and drives behind SAT USB bridges.

use serde_json::Value;

use crate::report::{AtaWear, DriveKind, DriveReport};

/// Fill the ATA half of `report` from `ata_smart_attributes`,
/// `smart_status`, and `ata_smart_error_log`; tracked fields the
/// drive omits are named in `unsupported`.
pub fn apply(root: &Value, report: &mut DriveReport) {
    if report.kind != DriveKind::Ata {
        return;
    }
    let Some(table) = root
        .get("ata_smart_attributes")
        .and_then(|a| a.get("table"))
        .and_then(Value::as_array)
    else {
        report.unsupported.push("ata.attributes_table".to_owned());
        return;
    };
    let wear = AtaWear {
        reallocated_sectors: raw_value(table, 5),
        pending_sectors: raw_value(table, 197),
        uncorrectable_sectors: raw_value(table, 198),
        health: root
            .get("smart_status")
            .and_then(|s| s.get("passed"))
            .and_then(Value::as_bool)
            .map(|passed| if passed { "passed" } else { "failed" }.to_owned()),
        error_log_count: root
            .get("ata_smart_error_log")
            .and_then(|e| e.get("count"))
            .and_then(Value::as_u64),
    };
    for (present, name) in [
        (
            wear.reallocated_sectors.is_some(),
            "ata.reallocated_sectors",
        ),
        (wear.pending_sectors.is_some(), "ata.pending_sectors"),
        (
            wear.uncorrectable_sectors.is_some(),
            "ata.uncorrectable_sectors",
        ),
        (wear.health.is_some(), "ata.health"),
    ] {
        if !present {
            report.unsupported.push(name.to_owned());
        }
    }
    report.ata = Some(wear);
}

/// The raw counter of attribute `id` (5, 197, 198, ...). The JSON
/// number is used directly; a decimal string form is parsed as a
/// fallback; anything else leaves the field unset for the caller
/// to record.
fn raw_value(table: &[Value], id: u64) -> Option<u64> {
    let entry = table
        .iter()
        .find(|e| e.get("id").and_then(Value::as_u64) == Some(id))?;
    let raw = entry.get("raw")?;
    raw.get("value")
        .and_then(Value::as_u64)
        .or_else(|| raw.get("string").and_then(Value::as_str)?.parse().ok())
}
