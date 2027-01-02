//! Shared rendering helpers. TOML and JSON print a report type
//! as is; the human form of each report is a function its
//! subcommand supplies and is for reading only.

use serde::Serialize;

use crate::cli::Format;

/// Render a report in the chosen format, newline-terminated.
/// `human` produces the terminal form.
pub fn render<T: Serialize>(report: &T, format: Format, human: fn(&T) -> String) -> String {
    let text = match format {
        Format::Human => return human(report),
        Format::Toml => toml::to_string_pretty(report).map_err(|e| e.to_string()),
        Format::Json => serde_json::to_string_pretty(report).map_err(|e| e.to_string()),
    };
    // Serializing these plain types cannot fail; if it ever does,
    // say so in the output instead of panicking.
    let text = text.unwrap_or_else(|e| format!("fleetctl: cannot serialize report: {e}"));
    format!("{}\n", text.trim_end())
}

/// Aligned text table, one line per row, no trailing spaces.
/// Columns listed in `right` are right-aligned (sizes, numbers).
pub fn align(rows: &[Vec<String>], right: &[usize]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths = vec![0usize; columns];
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.len());
        }
    }
    let mut out = String::new();
    for row in rows {
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(i, cell)| match right.contains(&i) {
                true => format!("{cell:>w$}", w = widths[i]),
                false => format!("{cell:<w$}", w = widths[i]),
            })
            .collect();
        out.push_str(cells.join("  ").trim_end());
        out.push('\n');
    }
    out
}

/// Bytes in binary units with one decimal (`1.5 GiB`); whole
/// bytes below 1 KiB.
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    format!("{value:.1} {}", UNITS[unit])
}
