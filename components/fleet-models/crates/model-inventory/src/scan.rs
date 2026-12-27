//! Walk the configured roots and list the models in them. Three
//! shapes are recognized: a Hugging Face hub cache entry
//! (`models--org--name/`), a model directory (`config.json` beside weight
//! files, or a `model_index.json` pipeline), and a
//! standalone weight file. Symlinks are never followed.

use std::collections::BTreeSet;
use std::path::Path;

use crate::classify::{bundled_format, file_format, joined, kind};
use crate::config::{ModelsConfig, Root};
use crate::entry::{Inventory, Model};

/// What a subtree adds up to.
#[derive(Default)]
struct Sum {
    bytes: u64,
    files: u64,
    newest: Option<std::time::SystemTime>,
    formats: BTreeSet<&'static str>,
}

/// Scan every root. An unreadable root is a problem in the
/// result, not a failure.
pub fn scan(config: &ModelsConfig) -> Inventory {
    let mut inventory = Inventory {
        configured: true,
        ..Inventory::default()
    };
    for root in &config.roots {
        match std::fs::symlink_metadata(&root.path) {
            Ok(meta) if meta.is_dir() => walk(config, root, &root.path, 0, &mut inventory),
            Ok(_) => inventory
                .problems
                .push(format!("{}: not a directory", root.path.display())),
            Err(e) => inventory
                .problems
                .push(format!("{}: {e}", root.path.display())),
        }
    }
    inventory
        .models
        .sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
    inventory.models.dedup_by(|a, b| a.path == b.path);
    inventory.total_bytes = inventory.models.iter().map(|m| m.bytes).sum();
    let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    inventory.generated_at = Some(now);
    inventory
}

/// List the models in `dir` and below.
fn walk(config: &ModelsConfig, root: &Root, dir: &Path, depth: u32, out: &mut Inventory) {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned());
    let name = name.unwrap_or_default();
    // A diffusers pipeline keeps its weights in subdirectories;
    // any other model directory has them beside its config.json.
    // A config.json alone says nothing (many tools keep one).
    let beside = || {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let mut names = entries.map(|e| e.file_name().to_string_lossy().into_owned());
        names.any(|n| bundled_format(&n).is_some())
    };
    let is_bundle =
        dir.join("model_index.json").is_file() || (dir.join("config.json").is_file() && beside());
    let hub_name = name.strip_prefix("models--").map(|n| n.replace("--", "/"));
    if hub_name.is_some() || is_bundle {
        let mut sum = Sum::default();
        measure(dir, 0, &mut sum);
        if hub_name.is_some() || !sum.formats.is_empty() {
            let label = hub_name.unwrap_or(name);
            out.models.push(model(config, root, dir, label, &sum));
            return;
        }
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return out.problems.push(format!("{}: {e}", dir.display())),
    };
    for entry in entries.flatten() {
        let (path, file_name) = (entry.path(), entry.file_name());
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() && depth < root.max_depth {
            walk(config, root, &path, depth + 1, out);
        } else if let (true, Some(format)) =
            (meta.is_file(), file_format(&file_name.to_string_lossy()))
        {
            let mut sum = Sum::default();
            add(&mut sum, &meta);
            sum.formats.insert(format);
            let label = file_name.to_string_lossy().into_owned();
            out.models.push(model(config, root, &path, label, &sum));
        }
    }
}

/// Add up everything under `dir`. A symlink adds its name to the
/// formats (hub cache snapshots are symlinks to blobs) but is
/// not followed or sized.
fn measure(dir: &Path, depth: u32, sum: &mut Sum) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if meta.is_dir() {
            if depth < 16 {
                measure(&entry.path(), depth + 1, sum);
            }
            continue;
        }
        if let Some(format) = bundled_format(&entry.file_name().to_string_lossy()) {
            sum.formats.insert(format);
        }
        if meta.is_file() {
            add(sum, &meta);
        }
    }
}

/// Count one regular file.
fn add(sum: &mut Sum, meta: &std::fs::Metadata) {
    sum.bytes += meta.len();
    sum.files += 1;
    if let Ok(modified) = meta.modified() {
        sum.newest = Some(sum.newest.map_or(modified, |newest| newest.max(modified)));
    }
}

/// The inventory entry for what was found at `path`.
fn model(config: &ModelsConfig, root: &Root, path: &Path, name: String, sum: &Sum) -> Model {
    let stamp = |time: std::time::SystemTime| {
        chrono::DateTime::<chrono::Local>::from(time)
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
    };
    Model {
        name,
        path: path.to_path_buf(),
        format: joined(&sum.formats),
        kind: kind(config, root, path),
        bytes: sum.bytes,
        files: sum.files,
        modified: sum.newest.map(stamp),
    }
}
