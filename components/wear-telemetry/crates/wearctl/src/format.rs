//! Render normalized drive reports as docs/wear-status.md lines.
//! A field the drive did not report prints `unknown`, never zero.

use smart_probe::{AtaWear, DriveKind, DriveReport, NvmeWear};

/// One `## <timestamp>` entry: heading, blank line, bullets.
pub fn entry(timestamp: &str, bullets: &[String]) -> String {
    let mut text = format!("## {timestamp}\n\n");
    for line in bullets {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// One drive bullet in the docs/wear-status.md field order.
pub fn bullet(report: &DriveReport) -> String {
    let head = format!(
        "- {} ({}, SN {}):",
        report.device,
        report.model.as_deref().unwrap_or("unknown"),
        report.serial.as_deref().unwrap_or("unknown"),
    );
    let temp = or_unknown(report.temperature_c.map(|c| format!("{c:.0}")));
    let fields = match report.kind {
        DriveKind::Nvme => nvme_fields(&report.nvme.clone().unwrap_or_default()),
        DriveKind::Ata => ata_fields(&report.ata.clone().unwrap_or_default()),
        DriveKind::Unknown => {
            return format!("{head} drive type not tracked yet (SAS: docs/issues.md ISSUE-3)");
        }
    };
    format!("{head} {fields}, {temp} C")
}

/// NVMe: wear, spare, TB written (two decimals under 10 TB so
/// young drives still show movement), media errors.
fn nvme_fields(w: &NvmeWear) -> String {
    let pct = |p: Option<f64>| or_unknown(p.map(|p| format!("{p:.0}%")));
    let tb = w.data_units_written_tb.map(|tb| {
        if tb < 10.0 {
            format!("{tb:.2}")
        } else {
            format!("{tb:.1}")
        }
    });
    format!(
        "wear {}, spare {}, {} TB written, media errors {}",
        pct(w.percentage_used),
        pct(w.available_spare_pct),
        or_unknown(tb),
        or_unknown(w.media_errors.map(|n| n.to_string())),
    )
}

/// ATA: health, reallocated, pending, uncorrectable, log errors.
fn ata_fields(w: &AtaWear) -> String {
    let count = |n: Option<u64>| or_unknown(n.map(|n| n.to_string()));
    format!(
        "health {}, reallocated {}, pending {}, uncorrectable {}, log errors {}",
        w.health.as_deref().unwrap_or("unknown"),
        count(w.reallocated_sectors),
        count(w.pending_sectors),
        count(w.uncorrectable_sectors),
        count(w.error_log_count),
    )
}

/// A rendered value, or the literal `unknown`.
fn or_unknown(value: Option<String>) -> String {
    value.unwrap_or_else(|| "unknown".to_owned())
}
