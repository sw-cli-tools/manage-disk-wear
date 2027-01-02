//! Per-node cache files: `<cache_dir>/<node>.toml` holds the last
//! `NodeView` of a node, so a restarted hub can still show nodes
//! that are powered down. Written by temp file and rename.

use std::path::{Path, PathBuf};

use catalog_types::NodeView;

/// Every cached view in `dir`, plus the problems met. A missing
/// directory is an empty cache; a bad file is skipped and named.
pub fn load_all(dir: &Path) -> (Vec<NodeView>, Vec<String>) {
    let mut views = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (views, problems);
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().is_none_or(|x| x != "toml") {
            continue;
        }
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| toml::from_str::<NodeView>(&text).map_err(|e| e.to_string()));
        match parsed {
            Ok(view) => views.push(view),
            Err(e) => problems.push(format!("ignoring hub cache {}: {e}", path.display())),
        }
    }
    (views, problems)
}

/// Write one node's view to its cache file.
pub fn save(dir: &Path, view: &NodeView) -> Result<(), String> {
    let path = file_for(dir, &view.name)?;
    let text = toml::to_string_pretty(view)
        .map_err(|e| format!("cannot serialize hub cache for {}: {e}", view.name))?;
    let failed = |e: std::io::Error| format!("cannot write hub cache {}: {e}", path.display());
    std::fs::create_dir_all(dir).map_err(failed)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(failed)?;
    std::fs::rename(&tmp, &path).map_err(failed)
}

/// The cache file of a node. Node names come from configuration,
/// but a name is still refused unless it is a plain file name, so
/// it can never address a path outside the cache directory.
pub fn file_for(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let plain = !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    match plain {
        true => Ok(dir.join(format!("{name}.toml"))),
        false => Err(format!("node name {name:?} cannot be a cache file name")),
    }
}
