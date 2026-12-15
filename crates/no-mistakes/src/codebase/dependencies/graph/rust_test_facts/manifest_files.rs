use super::manifests::{Manifest, Package};
use super::RustTestFacts;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub(super) struct PreparedManifests {
    pub(super) raw: FxHashMap<PathBuf, toml::Value>,
    pub(super) crates: FxHashMap<PathBuf, Package>,
    pub(super) roots: PathSet,
    pub(super) external_targets: Vec<(PathBuf, PathBuf)>,
    pub(super) rust_inventory: PathSet,
}

fn fixture_directory<'a>(root: &Path, path: &'a Path) -> Option<&'a Path> {
    let directory = path.strip_prefix(root).ok()?.parent()?;
    let top = directory.components().next()?.as_os_str();
    (top == "fixtures" || top == "test-cases").then_some(directory)
}

fn workspace_patterns(value: &toml::Value, key: &str) -> Option<globset::GlobSet> {
    let patterns = value
        .get("workspace")?
        .get(key)?
        .as_array()?
        .iter()
        .filter_map(toml::Value::as_str)
        .map(|pattern| {
            pattern
                .trim_start_matches("./")
                .trim_end_matches('/')
                .to_owned()
        })
        .collect::<Vec<_>>();
    super::super::cargo_member_globset(&patterns)
}

fn load(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    plan_mode: bool,
) -> (
    FxHashMap<PathBuf, Manifest>,
    FxHashMap<PathBuf, toml::Value>,
    PathSet,
) {
    let mut manifests = FxHashMap::default();
    let mut raw = FxHashMap::default();
    let mut failed = PathSet::default();
    // Read the root first so workspace membership is independent of inventory order.
    let root_manifest = crate::config::resolve(root, Path::new("Cargo.toml"));
    let paths = files.iter().filter(|path| path.ends_with("Cargo.toml"));
    let mut members: Option<globset::GlobSet> = None;
    let mut excludes: Option<globset::GlobSet> = None;
    for path in paths
        .clone()
        .filter(|p| **p == root_manifest)
        .chain(paths.filter(|p| **p != root_manifest))
    {
        if let Some(directory) = fixture_directory(root, path).filter(|_| plan_mode) {
            if !members.as_ref().is_some_and(|set| set.is_match(directory))
                || excludes.as_ref().is_some_and(|set| set.is_match(directory))
            {
                continue;
            }
        }
        let value = sources
            .read_path(path)
            .ok()
            .and_then(|source| toml::from_str::<toml::Value>(&source).ok());
        let parsed = value
            .as_ref()
            .and_then(|val| Manifest::deserialize(val.clone()).ok());
        match (value, parsed, path.parent()) {
            (Some(val), Some(manifest), Some(directory)) => {
                if plan_mode && directory == root {
                    members = workspace_patterns(&val, "members");
                    excludes = workspace_patterns(&val, "exclude");
                }
                manifests.insert(directory.to_path_buf(), manifest);
                raw.insert(directory.to_path_buf(), val);
            }
            _ => {
                failed.insert(path.clone());
            }
        }
    }
    (manifests, raw, failed)
}

pub(super) fn prepare(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    plan_mode: bool,
    facts: &mut RustTestFacts,
) -> PreparedManifests {
    let (manifests, raw, failed) = load(root, files, sources, plan_mode);
    facts.failed_manifests = failed;
    facts.parsed_manifest_dirs.extend(manifests.keys().cloned());
    let inherited_editions: FxHashMap<_, _> = manifests
        .iter()
        .filter_map(|(directory, manifest)| {
            let workspace = match manifest.workspace_path(directory) {
                Some(path) => manifests.get(&path),
                None => directory
                    .ancestors()
                    .filter_map(|path| manifests.get(path))
                    .find(|m| m.is_workspace()),
            };
            Some((
                directory.clone(),
                workspace?.workspace_edition()?.to_owned(),
            ))
        })
        .collect();
    let rust_inventory: PathSet = files
        .iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "rs"))
        .cloned()
        .collect();
    let mut roots = PathSet::default();
    let mut external_targets = Vec::new();
    let mut crates = fx_map();
    for (directory, manifest) in manifests {
        manifest.record_explicit_targets(
            &directory,
            &mut facts.target_owners,
            &mut external_targets,
        );
        let inherited = inherited_editions.get(&directory).map(String::as_str);
        if let Some(package) = manifest.package(
            &directory,
            inherited,
            &rust_inventory,
            &mut roots,
            &mut facts.explicit_tests,
        ) {
            crates.insert(directory, package);
        }
    }
    PreparedManifests {
        raw,
        crates,
        roots,
        external_targets,
        rust_inventory,
    }
}
