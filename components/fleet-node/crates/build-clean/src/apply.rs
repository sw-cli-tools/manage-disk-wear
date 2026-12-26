//! Carry out a plan: remove exactly the paths it lists, under the
//! Cargo build lock, logging each removal. A path that fails is
//! reported and the rest go on.

use std::path::Path;

use crate::level::{Item, Outcome, Plan};
use crate::plan::removable;

/// Apply `plan`, logging to `log` as node `node`. If a build
/// holds the lock, nothing is removed and the reason is the
/// outcome's only problem.
pub fn apply(plan: &Plan, log: &Path, node: &str) -> Outcome {
    let mut outcome = Outcome {
        placement: plan.placement.clone(),
        level: plan.level,
        freed_bytes: 0,
        problems: Vec::new(),
        removed: Vec::new(),
    };
    let _locks = match crate::lock::acquire(&plan.locks) {
        Ok(locks) => locks,
        Err(why) => {
            outcome.problems.push(why);
            return outcome;
        }
    };
    for item in &plan.items {
        match remove(&plan.placement, item) {
            Ok(()) => {
                outcome.freed_bytes += item.bytes;
                outcome.removed.push(item.clone());
                let logged = crate::audit::record(log, node, &plan.placement, plan.level, item);
                outcome.problems.extend(logged.err());
            }
            Err(why) => outcome.problems.push(why),
        }
    }
    outcome
}

/// Remove one planned path. Checked again at the moment of
/// removal: it must still be inside the checkout and must not be
/// a symlink. `remove_dir_all` does not follow symlinks inside.
fn remove(placement: &Path, item: &Item) -> Result<(), String> {
    let path = &item.path;
    if !path.starts_with(placement) || path == placement {
        return Err(format!(
            "refused {}: not inside the checkout",
            path.display()
        ));
    }
    if !removable(path) {
        return Err(format!("refused {}: missing or a symlink", path.display()));
    }
    let removed = match path.is_dir() {
        true => std::fs::remove_dir_all(path),
        false => std::fs::remove_file(path),
    };
    removed.map_err(|e| format!("cannot remove {}: {e}", path.display()))
}
