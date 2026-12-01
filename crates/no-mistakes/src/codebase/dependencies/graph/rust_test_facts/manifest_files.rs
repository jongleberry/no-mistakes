use super::manifests::Manifest;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, PathSet};
use std::path::PathBuf;

pub(super) fn load(
    files: &[PathBuf],
    sources: &SourceStore,
) -> (FxHashMap<PathBuf, Manifest>, PathSet) {
    let mut manifests = FxHashMap::default();
    let mut failed = PathSet::default();
    for path in files.iter().filter(|path| path.ends_with("Cargo.toml")) {
        let parsed = sources
            .read_path(path)
            .ok()
            .and_then(|source| toml::from_str(&source).ok());
        match (parsed, path.parent()) {
            (Some(manifest), Some(directory)) => {
                manifests.insert(directory.to_path_buf(), manifest);
            }
            _ => {
                failed.insert(path.clone());
            }
        }
    }
    (manifests, failed)
}
