use super::super::manifests::Manifest;
use crate::codebase::lang_frontends::source_text::SourceLanguage;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use rayon::prelude::*;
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
        let source = match sources.read_path(&path) {
            Ok(source) => source,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    sources.record_unread_source(&path, SourceLanguage::Rust, &error);
                    failed.insert(path);
                } else if known.contains(&path) {
                    failed.insert(path);
                }
                continue;
            }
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

/// The manifests that no listed package loaded, parsed, and those that could
/// not be.
pub(super) type OtherManifests = (FxHashMap<PathBuf, toml::Value>, PathSet);

pub(super) fn other_manifests(
    all_files: &[PathBuf],
    loaded: &FxHashMap<PathBuf, toml::Value>,
    failed: &PathSet,
    sources: &SourceStore,
) -> OtherManifests {
    let read: Vec<_> = all_files
        .par_iter()
        .filter(|path| path.ends_with("Cargo.toml") && !failed.contains(*path))
        .filter_map(|path| Some((path, path.parent()?)))
        .filter(|(_, dir)| !loaded.contains_key(*dir))
        .map(|(path, dir)| {
            // A failed read is kept with the manifests that do not parse.
            // ast-grep-ignore: no-discarded-source-read
            let source = sources.read_path(path).ok();
            let value = source.and_then(|text| toml::from_str::<toml::Value>(&text).ok());
            (path, dir, value)
        })
        .collect();
    let mut others = OtherManifests::default();
    for (path, dir, value) in read {
        match value {
            Some(value) => {
                others.0.insert(dir.to_path_buf(), value);
            }
            None => {
                others.1.insert(path.clone());
            }
        }
    }
    others
}

/// The folders whose manifest declares a package, listed or not.
pub(super) fn package_dirs<'a>(
    manifests: impl Iterator<Item = (&'a PathBuf, &'a toml::Value)>,
) -> PathSet {
    manifests
        .filter(|(_, value)| value.get("package").is_some())
        .map(|(dir, _)| dir.clone())
        .collect()
}

/// The nearest of `dirs` at or above `path`.
pub(super) fn nearest<'a>(dirs: &PathSet, path: &'a Path) -> Option<&'a Path> {
    path.ancestors().find(|dir| dirs.contains(*dir))
}

/// Targets that the manifest in a folder takes from another package, or from no
/// package.
pub(super) fn borrowed_targets<'a>(
    manifests: impl Iterator<Item = (&'a PathBuf, &'a toml::Value)>,
    package_dirs: &PathSet,
) -> Vec<(PathBuf, PathBuf)> {
    manifests
        .filter_map(|(dir, value)| {
            let manifest = Manifest::deserialize(value.clone()).ok()?;
            let mut targets = manifest.declared_paths(dir);
            targets.retain(|path| nearest(package_dirs, path) != Some(dir.as_path()));
            Some(targets.into_iter().map(|path| (dir.clone(), path)))
        })
        .flatten()
        .collect()
}

pub(super) fn package_display_name(
    root: &Path,
    dir: &Path,
    configured_roots: &[PathBuf],
    configured_names: &[String],
) -> String {
    if let Some((_, name)) = configured_roots
        .iter()
        .zip(configured_names.iter())
        .find(|(cfg_root, _)| cfg_root.as_path() == dir)
    {
        return name.trim_end_matches('/').to_string();
    }
    let rel = dir.strip_prefix(root).unwrap_or(dir);
    if rel.as_os_str().is_empty() {
        ".".to_string()
    } else {
        no_mistakes_invocation::RepoPath::slash_os_display(rel)
    }
}

impl super::OrdinaryWorkspace {
    pub(crate) fn name_of(&self, root: &Path, dir: &Path) -> String {
        let listed = self.packages.get(dir).map(|package| package.name.clone());
        listed.unwrap_or_else(|| package_display_name(root, dir, &[], &[]))
    }
}

/// Single-target local dependency aliases declared by the manifest.
pub(super) fn local_dep_names(
    resolution: &super::WorkspaceResolution,
    dir: &Path,
    manifest: &toml::Value,
) -> crate::fx::FxHashSet<String> {
    let sections = ["dependencies", "dev-dependencies", "build-dependencies"];
    let (aliases, _) = resolution.resolve_section_aliases(dir, manifest, &sections, |_| true);
    aliases.into_keys().collect()
}

pub(crate) struct OrdinaryPackage {
    pub(crate) name: String,
    pub(crate) library_name: String,
    pub(crate) library: Option<PathBuf>,
    pub(crate) build_script: Option<PathBuf>,
    pub(crate) dep_aliases: FxHashMap<String, PathBuf>,
    pub(crate) build_dep_aliases: FxHashMap<String, PathBuf>,
    pub(crate) dep_packages: Vec<PathBuf>,
    /// Local dependency names (registry crates cannot reach workspace files).
    pub(crate) local_deps: crate::fx::FxHashSet<String>,
    /// The dependency closure, or `None` when it cannot be proven.
    pub(crate) reachable: Option<PathSet>,
}
