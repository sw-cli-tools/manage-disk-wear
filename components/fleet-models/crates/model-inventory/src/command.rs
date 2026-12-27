//! `fleetctl models`: this node's model inventory on the
//! command line.

use std::path::Path;

use crate::entry::{Inventory, Kind};

/// Print the inventory of the models configuration at `config`
/// as `format` (`human`, `toml` or `json`). Exit 0: printed, all
/// roots read; 1: printed, some root had a problem; 2: the
/// configuration did not load.
pub fn run(config: &Path, format: &str) -> i32 {
    let inventory = match crate::config::load(config) {
        Ok(config) => crate::scan(&config),
        Err(why) => {
            eprintln!("fleetctl: {why}");
            return 2;
        }
    };
    let text = match format {
        "json" => serde_json::to_string_pretty(&inventory).map_err(|e| e.to_string()),
        "toml" => toml::to_string(&inventory).map_err(|e| e.to_string()),
        _ => Ok(table(&inventory)),
    };
    match text {
        Ok(text) => println!("{}", text.trim_end()),
        Err(why) => {
            eprintln!("fleetctl: cannot print the inventory: {why}");
            return 2;
        }
    }
    for problem in &inventory.problems {
        eprintln!("fleetctl: {problem}");
    }
    i32::from(!inventory.problems.is_empty())
}

/// Bytes in binary units, one decimal.
pub fn human_bytes(bytes: u64) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    match unit {
        0 => format!("{bytes} B"),
        _ => format!("{value:.1} {}", units[unit]),
    }
}

/// A kind as the configuration spells it.
pub fn kind_name(kind: Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(|| "unknown".to_string())
}

/// The human table: largest first, then a total line.
pub fn table(inventory: &Inventory) -> String {
    if inventory.models.is_empty() {
        return "no models found under the configured roots".to_string();
    }
    let mut rows = vec![["SIZE", "FORMAT", "KIND", "MODIFIED", "NAME", "PATH"].map(String::from)];
    for model in &inventory.models {
        let day = model
            .modified
            .as_deref()
            .map(|m| m[..m.len().min(10)].to_string());
        rows.push([
            human_bytes(model.bytes),
            model.format.clone(),
            kind_name(model.kind),
            day.unwrap_or_else(|| "unknown".to_string()),
            model.name.clone(),
            model.path.display().to_string(),
        ]);
    }
    let width = |c: usize| rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0);
    let widths: Vec<usize> = (0..5).map(width).collect();
    let mut lines: Vec<String> = rows
        .iter()
        .map(|row| {
            let size = format!("{:>w$}", row[0], w = widths[0]);
            let middle: Vec<String> = (1..5)
                .map(|c| format!("{:<w$}", row[c], w = widths[c]))
                .collect();
            format!("{size}  {}  {}", middle.join("  "), row[5])
        })
        .collect();
    lines.push(format!(
        "{:>w$}  total in {} models",
        human_bytes(inventory.total_bytes),
        inventory.models.len(),
        w = widths[0]
    ));
    lines.join("\n")
}
