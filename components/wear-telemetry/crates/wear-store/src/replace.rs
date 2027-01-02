//! Atomic replacement of a store file.

use std::path::Path;

use crate::series::StoreError;

/// Write `text` to a temp file in the same directory, then rename
/// it over `path`. The result is readable by every user whatever
/// the writer's umask: `wearctl snapshot` runs as root, and the
/// node manager reads the store as an ordinary user.
pub fn replace(path: &Path, text: &str) -> Result<(), StoreError> {
    let tmp = path.with_extension("tmp");
    let failed = |source| StoreError::Write {
        path: tmp.clone(),
        source,
    };
    std::fs::write(&tmp, text).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, PermissionsExt::from_mode(0o644)).map_err(failed)?;
    }
    std::fs::rename(&tmp, path).map_err(|source| StoreError::Write {
        path: path.to_path_buf(),
        source,
    })
}
