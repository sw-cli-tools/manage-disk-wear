//! Renderings of a node report. TOML and JSON print the
//! `NodeReport` type as is; the human table is for reading only.
//! A value the scan could not establish prints as `unknown`.

use catalog_types::{NodeReport, Placement};

use crate::cli::Format;

/// Column headings of the human table.
const HEADINGS: [&str; 7] = [
    "PROJECT",
    "PATH",
    "BRANCH",
    "GIT",
    "SAGA / STEP",
    "TOTAL",
    "BUILD",
];

/// Render a report in the chosen format, newline-terminated.
pub fn render(report: &NodeReport, format: Format) -> String {
    let text = match format {
        Format::Human => return table(report),
        Format::Toml => toml::to_string_pretty(report).map_err(|e| e.to_string()),
        Format::Json => serde_json::to_string_pretty(report).map_err(|e| e.to_string()),
    };
    // Serializing these plain types cannot fail; if it ever does,
    // say so in the output instead of panicking.
    let text = text.unwrap_or_else(|e| format!("fleetctl: cannot serialize report: {e}"));
    format!("{}\n", text.trim_end())
}

/// Aligned table, one line per placement, sizes right-aligned.
pub fn table(report: &NodeReport) -> String {
    let mut rows = vec![HEADINGS.map(str::to_string)];
    rows.extend(report.placements.iter().map(row));
    let mut widths = [0usize; 7];
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.len());
        }
    }
    let mut out = String::new();
    for row in &rows {
        let cells: Vec<String> = (0..7)
            .map(|i| match i {
                5 | 6 => format!("{:>w$}", row[i], w = widths[i]),
                _ => format!("{:<w$}", row[i], w = widths[i]),
            })
            .collect();
        out.push_str(cells.join("  ").trim_end());
        out.push('\n');
    }
    out
}

/// The table cells of one placement.
fn row(p: &Placement) -> [String; 7] {
    let unknown = || "unknown".to_string();
    let git = p.git.as_ref();
    let state = git.map_or_else(unknown, |g| {
        let mut s = if g.dirty { "dirty" } else { "clean" }.to_string();
        if let (Some(a), Some(b)) = (g.ahead, g.behind)
            && (a, b) != (0, 0)
        {
            s.push_str(&format!(" +{a} -{b}"));
        }
        s
    });
    let saga = p.saga.as_ref().map_or_else(
        || "-".to_string(),
        |s| {
            let slug = s.step_slug.as_deref().unwrap_or("unknown");
            let status = s.step_status.as_deref().unwrap_or("unknown");
            format!("{} {:03}-{slug} ({status})", s.name, s.current_step)
        },
    );
    [
        p.project.clone(),
        p.path.display().to_string(),
        git.map_or_else(unknown, |g| {
            g.branch.clone().unwrap_or_else(|| "(detached)".to_string())
        }),
        state,
        saga,
        p.usage.map_or_else(unknown, |u| human_bytes(u.total_bytes)),
        p.usage.map_or_else(unknown, |u| human_bytes(u.build_bytes)),
    ]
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
