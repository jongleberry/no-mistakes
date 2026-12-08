use std::path::{Path, PathBuf};

pub(super) fn manifest_key(root: &Path, path: Option<&Path>) -> Option<PathBuf> {
    path.map(|path| {
        let path = crate::config::resolve(root, path);
        super::super::ts_resolver::normalize_path(&path)
    })
}
