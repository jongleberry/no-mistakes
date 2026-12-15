use super::manifests::Manifest;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, PathSet};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub(super) struct LoadedManifests {
    pub(super) manifests: FxHashMap<PathBuf, Manifest>,
    pub(super) raw: FxHashMap<PathBuf, toml::Value>,
    pub(super) failed: PathSet,
}

fn is_fixture_manifest(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root)
        .ok()
        .and_then(|rel| rel.components().next())
        .and_then(|comp| comp.as_os_str().to_str())
        .is_some_and(|dir| matches!(dir, "test-cases" | "fixtures"))
}

pub(super) fn load(root: &Path, files: &[PathBuf], sources: &SourceStore, plan_mode: bool) -> LoadedManifests {
    let mut manifests = FxHashMap::default();
    let mut raw = FxHashMap::default();
    let mut failed = PathSet::default();
    for path in files
        .iter()
        .filter(|path| path.ends_with("Cargo.toml") && (!plan_mode || !is_fixture_manifest(root, path)))
    {
        let value = sources
            .read_path(path)
            .ok()
            .and_then(|source| toml::from_str::<toml::Value>(&source).ok());
        let parsed = value
            .as_ref()
            .and_then(|val| Manifest::deserialize(val.clone()).ok());
        match (value, parsed, path.parent()) {
            (Some(val), Some(manifest), Some(directory)) => {
                manifests.insert(directory.to_path_buf(), manifest);
                raw.insert(directory.to_path_buf(), val);
            }
            _ => {
                failed.insert(path.clone());
            }
        }
    }
    LoadedManifests {
        manifests,
        raw,
        failed,
    }
}
