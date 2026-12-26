//! `fleetctl projects`: scan this node and print one row per
//! placement. Problems with a placement or a root are reported,
//! never fatal.

use std::path::Path;

use catalog_types::config::{ConfigError, load};
use catalog_types::{NodeReport, Placement};

use crate::cli::{Format, Sort};
use crate::format::{align, human_bytes, render};

/// Run the command. Exit 0: clean scan; 1: some placements or
/// roots had problems; 2: the configuration did not load.
pub fn run(config: &Path, format: Format, git: &Path, sort: Sort) -> i32 {
    let report = match report(config, git, sort) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("fleetctl: {err}");
            return 2;
        }
    };
    print!("{}", render(&report, format, table));
    if format == Format::Human {
        for problem in problems(&report) {
            eprintln!("fleetctl: {problem}");
        }
    }
    i32::from(!problems(&report).is_empty())
}

/// Load the configuration, scan the node it describes, and order
/// the placements (unknown sizes sort last).
pub fn report(config: &Path, git: &Path, sort: Sort) -> Result<NodeReport, ConfigError> {
    let config = load(config)?;
    let (mut placements, problems) = project_scan::scan(&config, git);
    let size = |p: &Placement| {
        p.usage.map(|u| match sort {
            Sort::Build => u.build_bytes,
            _ => u.total_bytes,
        })
    };
    if sort != Sort::Path {
        placements.sort_by_key(|p| std::cmp::Reverse(size(p)));
    }
    Ok(NodeReport {
        node: config.node.name,
        generated_at: None,
        placements,
        problems,
    })
}

/// Every problem in a report, each naming where it happened.
pub fn problems(report: &NodeReport) -> Vec<String> {
    let rows = report.placements.iter().flat_map(|p| {
        p.errors
            .iter()
            .map(move |e| format!("{}: {e}", p.path.display()))
    });
    report.problems.iter().cloned().chain(rows).collect()
}

/// The human table: a heading, one line per placement, and a
/// totals line.
pub fn table(report: &NodeReport) -> String {
    let headings = [
        "PROJECT",
        "PATH",
        "BRANCH",
        "GIT",
        "SAGA / STEP",
        "TOTAL",
        "BUILD",
    ];
    let mut rows = vec![headings.map(str::to_string).to_vec()];
    rows.extend(report.placements.iter().map(row));
    let usage = || report.placements.iter().filter_map(|p| p.usage);
    let dirty = report
        .placements
        .iter()
        .filter(|p| p.git.as_ref().is_some_and(|g| g.dirty));
    let totals = format!(
        "{} checkouts ({} with uncommitted changes): {} on disk = {} build output + {} git + {} source\n",
        report.placements.len(),
        dirty.count(),
        human_bytes(usage().map(|u| u.total_bytes).sum()),
        human_bytes(usage().map(|u| u.build_bytes).sum()),
        human_bytes(usage().map(|u| u.git_bytes).sum()),
        human_bytes(usage().map(|u| u.source_bytes).sum()),
    );
    align(&rows, &[5, 6]) + &totals
}

/// The table cells of one placement; a value the scan could not
/// establish prints as `unknown`.
fn row(p: &Placement) -> Vec<String> {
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
    vec![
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
