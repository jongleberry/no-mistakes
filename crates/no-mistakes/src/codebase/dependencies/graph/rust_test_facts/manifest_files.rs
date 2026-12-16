use super::manifests::{Manifest, Package};
use super::{RustTestFacts, WorkspaceDepGraph};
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

fn excluded(relative: &Path, patterns: Option<&globset::GlobSet>) -> bool {
    patterns.is_some_and(|set| set.is_match(relative))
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
    let mut pending: FxHashMap<_, _> = files
        .iter()
        .filter(|path| path.ends_with("Cargo.toml"))
        .filter_map(|path| Some((path.parent()?, path)))
        .collect();
    // Process workspace members before unrelated packages. Removing a directory
    // from pending ensures cyclic paths never cause a second read or parse.
    let mut members = vec![root.to_path_buf()];
    let mut excludes: Option<globset::GlobSet> = None;
    let mut others: Vec<_> = pending
        .values()
        .filter(|path| !plan_mode || fixture_directory(root, path).is_none())
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    while let Some((directory, member)) = members
        .pop()
        .map(|dir| (dir, true))
        .or_else(|| others.pop().map(|dir| (dir, false)))
    {
        let Some(path) = pending.remove(directory.as_path()) else {
            continue;
        };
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
                    excludes = workspace_patterns(&val, "exclude");
                    if let Some(patterns) = workspace_patterns(&val, "members") {
                        members.extend(pending.keys().filter_map(|dir| {
                            let relative = dir.strip_prefix(root).ok()?;
                            (patterns.is_match(relative) && !excluded(relative, excludes.as_ref()))
                                .then(|| dir.to_path_buf())
                        }));
                    }
                }
                let workspace_manifest = if directory == root {
                    Some(&val)
                } else {
                    raw.get(root)
                };
                if let Some(workspace) = workspace_manifest
                    .filter(|_| plan_mode && member)
                    .and_then(|m| m.get("workspace"))
                {
                    let paths = super::manifests::workspace_deps::member_paths(
                        root, workspace, directory, &val,
                    );
                    members.extend(paths.into_iter().filter(|path| {
                        path.strip_prefix(root)
                            .is_ok_and(|rel| !excluded(rel, excludes.as_ref()))
                    }));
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

impl PreparedManifests {
    pub(super) fn dependencies(&self, root: &Path, sources: &SourceStore) -> WorkspaceDepGraph {
        let mut graph = WorkspaceDepGraph::collect(&self.raw, &self.crates, &self.rust_inventory);
        // A root Cargo patch can redirect a registry dependency without a manifest edge.
        graph.dependency_overrides |= [".cargo/config", ".cargo/config.toml"].iter().any(|file| {
            let path = no_mistakes_invocation::RepoPath::parse(file).expect("static Cargo config");
            sources
                .read_path(&path.to_os_path(root))
                .ok()
                .and_then(|text| toml::from_str::<toml::Value>(&text).ok())
                .is_some_and(|config| config.get("patch").is_some())
        });
        graph
    }
}
