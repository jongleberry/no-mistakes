use super::super::manifests::Manifest;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn load_manifests(
    root: &Path,
    all_files: &[PathBuf],
    configured_roots: &[PathBuf],
    sources: &SourceStore,
) -> (
    FxHashMap<PathBuf, Manifest>,
    FxHashMap<PathBuf, toml::Value>,
    PathSet,
) {
    let known: PathSet = all_files
        .iter()
        .filter(|p| p.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml"))
        .cloned()
        .collect();
    let mut queue: Vec<PathBuf> = known
        .iter()
        .filter(|p| {
            p.parent().is_some_and(|dir| {
                configured_roots
                    .iter()
                    .any(|r| dir.starts_with(r) || (r.starts_with(dir) && dir.starts_with(root)))
            })
        })
        .cloned()
        .collect();
    for cfg_root in configured_roots {
        for anc in cfg_root.ancestors().take_while(|a| a.starts_with(root)) {
            queue.push(anc.join("Cargo.toml"));
        }
    }
    let (mut visited, mut manifests, mut raw, mut failed) =
        (BTreeSet::new(), fx_map(), fx_map(), PathSet::default());
    while let Some(path) = queue.pop() {
        if !visited.insert(path.clone()) {
            continue;
        }
        let Ok(source) = sources.read_path(&path) else {
            if known.contains(&path) {
                failed.insert(path);
            }
            continue;
        };
        let value = toml::from_str::<toml::Value>(&source).ok();
        let parsed = value
            .as_ref()
            .and_then(|v| Manifest::deserialize(v.clone()).ok());
        match (value, parsed, path.parent()) {
            (Some(val), Some(manifest), Some(dir)) => {
                if let Some(ws_dir) = manifest.workspace_path(dir) {
                    queue.push(ws_dir.join("Cargo.toml"));
                }
                manifests.insert(dir.to_path_buf(), manifest);
                raw.insert(dir.to_path_buf(), val);
            }
            _ => {
                failed.insert(path);
            }
        }
    }
    (manifests, raw, failed)
}
