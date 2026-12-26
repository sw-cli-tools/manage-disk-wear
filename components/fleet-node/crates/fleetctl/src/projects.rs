//! `fleetctl projects`: scan this node and print one row per
//! placement. Problems with a placement or a root are reported,
//! never fatal.

use std::path::Path;

use catalog_types::NodeReport;
use catalog_types::config::{ConfigError, load};

use crate::cli::Format;

/// Run the command. Exit 0: clean scan; 1: some placements or
/// roots had problems; 2: the configuration did not load.
pub fn run(config: &Path, format: Format, git: &Path) -> i32 {
    let report = match report(config, git) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("fleetctl: {err}");
            return 2;
        }
    };
    print!("{}", crate::format::render(&report, format));
    if format == Format::Human {
        for problem in problems(&report) {
            eprintln!("fleetctl: {problem}");
        }
    }
    i32::from(!problems(&report).is_empty())
}

/// Load the configuration and scan the node it describes.
pub fn report(config: &Path, git: &Path) -> Result<NodeReport, ConfigError> {
    let config = load(config)?;
    let (placements, problems) = project_scan::scan(&config, git);
    Ok(NodeReport {
        node: config.node.name,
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
