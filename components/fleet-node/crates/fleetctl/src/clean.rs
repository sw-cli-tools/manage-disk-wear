//! `fleetctl clean`: remove rebuildable Cargo build output from
//! one checkout. A dry run unless `--confirm` names the checkout;
//! the plan is always printed first.

use std::path::{Path, PathBuf};

use build_clean::{Level, Outcome, Plan};
use catalog_types::NodeConfig;

use crate::cli::Format;
use crate::format::{align, human_bytes, render};

/// Run the command. Exit 0: plan printed (dry run) or everything
/// in it removed; 1: a build is running, or some path could not
/// be removed or logged; 2: the configuration did not load, the
/// path is not a checkout under the scan roots, or `--confirm`
/// does not name it.
pub fn run(
    config: &Path,
    checkout: &Path,
    level: Level,
    confirm: Option<&str>,
    format: Format,
) -> i32 {
    let ready = catalog_types::config::load(config)
        .map_err(|e| e.to_string())
        .and_then(|config| Ok((placement(&config, checkout)?, config)))
        .and_then(|(repo, config)| Ok((build_clean::plan(&repo, level)?, config)));
    let (plan, config) = match ready {
        Ok(ready) => ready,
        Err(why) => {
            eprintln!("fleetctl: {why}");
            return 2;
        }
    };
    let name = plan
        .placement
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let Some(confirm) = confirm else {
        print!("{}", render(&plan, format, plan_text));
        return i32::from(!plan.blocked.is_empty());
    };
    if name.as_deref() != Some(confirm) {
        let want = name.unwrap_or_default();
        eprintln!(
            "fleetctl: --confirm {confirm} does not name this checkout; nothing deleted (expected --confirm {want})"
        );
        return 2;
    }
    let outcome = build_clean::apply(&plan, &config.clean.audit_log, &config.node.name);
    print!("{}", render(&outcome, format, outcome_text));
    i32::from(!outcome.problems.is_empty())
}

/// The checkout `path` names, if it is one the scan would find
/// under the configured roots. Cleanup never runs anywhere else.
pub fn placement(config: &NodeConfig, path: &Path) -> Result<PathBuf, String> {
    let wanted = path
        .canonicalize()
        .map_err(|e| format!("cannot resolve {}: {e}", path.display()))?;
    let (repos, _) = project_scan::discover::discover(&config.scan);
    let found = repos
        .into_iter()
        .any(|repo| repo.canonicalize().is_ok_and(|r| r == wanted));
    match found {
        true => Ok(wanted),
        false => Err(format!(
            "{} is not a checkout under the configured scan roots; nothing deleted",
            wanted.display()
        )),
    }
}

/// The human form of a plan: every path with its size, the total,
/// and how to carry it out.
pub fn plan_text(plan: &Plan) -> String {
    let name = plan
        .placement
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let mut out = format!("DRY RUN: nothing deleted. {}\n", plan.placement.display());
    if plan.items.is_empty() {
        out.push_str("nothing to remove at this level\n");
        return out;
    }
    out.push_str(&item_table(&plan.items, plan.total_bytes, "would free"));
    for why in &plan.blocked {
        out.push_str(&format!("BLOCKED: {why}\n"));
    }
    if matches!(
        plan.level,
        Level::KeepBinaries | Level::Profile | Level::Target
    ) {
        out.push_str("note: the next build here writes this much back to this drive\n");
    }
    out.push_str(&format!(
        "to delete: repeat the command with --confirm {}\n",
        name.unwrap_or_default()
    ));
    out
}

/// The human form of an outcome: what was removed and what failed.
pub fn outcome_text(outcome: &Outcome) -> String {
    let mut out = format!("DELETED from {}\n", outcome.placement.display());
    out.push_str(&item_table(&outcome.removed, outcome.freed_bytes, "freed"));
    for problem in &outcome.problems {
        out.push_str(&format!("PROBLEM: {problem}\n"));
    }
    out
}

/// Sizes and paths, then a total line.
fn item_table(items: &[build_clean::Item], total: u64, verb: &str) -> String {
    let mut rows: Vec<Vec<String>> = items
        .iter()
        .map(|i| vec![human_bytes(i.bytes), i.path.display().to_string()])
        .collect();
    rows.push(vec![human_bytes(total), format!("total {verb}")]);
    align(&rows, &[0])
}
