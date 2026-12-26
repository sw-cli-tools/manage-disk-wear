//! Project identity. The same repository checked out on several
//! nodes must get the same id whatever URL form each clone used,
//! so the id is the remote reduced to `host/owner/name`.

use std::path::Path;

/// Project id for a checkout: the normalized `origin` URL when
/// there is one, else `local/<directory name>`.
pub fn project_id(remote: Option<&str>, path: &Path) -> String {
    if let Some(id) = remote.and_then(normalize_remote) {
        return id;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unnamed".to_string());
    format!("local/{name}")
}

/// Reduce a git remote URL to lowercase `host/path`: no scheme,
/// user, port, trailing slash, or `.git`. `None` when no host and
/// path can be found (a local path remote, an empty string).
pub fn normalize_remote(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest.to_string(),
        // scp form `user@host:owner/name`; a plain path is not a remote id.
        None => {
            let (host, path) = url.split_once(':')?;
            if host.contains('/') || path.is_empty() {
                return None;
            }
            format!("{host}/{path}")
        }
    };
    let rest = rest.rsplit_once('@').map_or(rest.as_str(), |(_, r)| r);
    let (host, path) = rest.split_once('/')?;
    let host = host.split_once(':').map_or(host, |(h, _)| h);
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path).trim_matches('/');
    if host.is_empty() || path.is_empty() {
        return None;
    }
    Some(format!("{host}/{path}").to_lowercase())
}
