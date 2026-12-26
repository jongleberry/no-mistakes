use super::super::manifests::workspace_deps::parse::{
    dep_entries_in, local_patches, parse_ws_dep, Patches, WorkspaceDep,
};
use super::super::manifests::workspace_deps_resolve::workspace_patterns;
use super::resolve_cargo_deps::CrateDepTarget;
use super::resolve_cargo_manifest::{classify_non_path_dep, merge_dep_target, read_toml_or_record};
use crate::codebase::lang_frontends::source_text::SourceLanguage;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) struct WorkspaceInfo {
    pub deps: FxHashMap<String, WorkspaceDep>,
    pub patches: Patches,
    pub excludes: Option<globset::GlobSet>,
}

pub(super) fn find_workspace<'a>(
    norm_root: &Path,
    pkg_root: &Path,
    raw: &toml::Value,
    sources: &SourceStore,
    cache: &'a mut FxHashMap<PathBuf, Option<WorkspaceInfo>>,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> Option<&'a WorkspaceInfo> {
    let ws_dir = raw
        .get("package")
        .and_then(|p| p.get("workspace"))
        .and_then(toml::Value::as_str)
        .map(|rel| normalize_path(&pkg_root.join(rel)))
        .or_else(|| {
            pkg_root
                .ancestors()
                .take_while(|a| a.starts_with(norm_root))
                .find(|a| load_workspace(a, sources, cache, parse_errors).is_some())
                .map(Path::to_path_buf)
        })?;
    let info = load_workspace(&ws_dir, sources, cache, parse_errors)?;
    let excluded = info.excludes.as_ref().is_some_and(|set| {
        pkg_root
            .strip_prefix(&ws_dir)
            .is_ok_and(|rel| !rel.as_os_str().is_empty() && set.is_match(rel))
    });
    (!excluded).then_some(info)
}

fn load_workspace<'a>(
    dir: &Path,
    sources: &SourceStore,
    cache: &'a mut FxHashMap<PathBuf, Option<WorkspaceInfo>>,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> Option<&'a WorkspaceInfo> {
    if !cache.contains_key(dir) {
        let info =
            read_toml_or_record(dir.join("Cargo.toml"), sources, parse_errors).and_then(|val| {
                let deps = val
                    .get("workspace")?
                    .get("dependencies")
                    .and_then(toml::Value::as_table)
                    .map(|t| {
                        t.iter()
                            .map(|(k, v)| (k.clone(), parse_ws_dep(dir, v)))
                            .collect()
                    })
                    .unwrap_or_default();
                Some(WorkspaceInfo {
                    deps,
                    patches: local_patches(dir, &val),
                    excludes: workspace_patterns(&val, "exclude"),
                })
            });
        cache.insert(dir.to_path_buf(), info);
    }
    cache.get(dir).and_then(Option::as_ref)
}

pub(super) fn has_repo_cargo_override(
    norm_root: &Path,
    pkgs: &[&PathBuf],
    sources: &SourceStore,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> bool {
    let mut seen = FxHashSet::default();
    pkgs.iter()
        .flat_map(|d| d.ancestors().take_while(|a| a.starts_with(norm_root)))
        .filter(|d| seen.insert(*d))
        .any(|d| {
            let legacy = d.join(".cargo").join("config");
            let path = if matches!(legacy.try_exists(), Ok(false)) {
                d.join(".cargo").join("config.toml")
            } else {
                legacy
            };
            if matches!(path.try_exists(), Ok(false)) {
                return false;
            }
            let text = match sources.read_path(&path) {
                Ok(text) => text,
                Err(err) => {
                    sources.record_unread_source(&path, SourceLanguage::Rust, &err);
                    parse_errors.insert(path, err.to_string());
                    return true;
                }
            };
            toml::from_str::<toml::Value>(&text).ok().is_none_or(|c| {
                ["patch", "replace", "include", "paths"]
                    .iter()
                    .any(|k| c.get(*k).is_some())
            })
        })
}

pub(super) fn collect_deps(
    pkg_root: &Path,
    raw: &toml::Value,
    sections: &[&str],
    ws_deps: Option<&FxHashMap<String, WorkspaceDep>>,
    patches: Option<&Patches>,
    pkg_lib_by_dir: &FxHashMap<PathBuf, PathBuf>,
    lib_name_by_path: &FxHashMap<PathBuf, String>,
) -> FxHashMap<String, CrateDepTarget> {
    let mut out: FxHashMap<String, CrateDepTarget> = fx_map();
    for (alias_key, spec) in dep_entries_in(raw, sections) {
        let (target, is_renamed) =
            classify_dep(pkg_root, alias_key, spec, ws_deps, patches, pkg_lib_by_dir);
        let alias = match &target {
            CrateDepTarget::Local(lib) if !is_renamed => lib_name_by_path
                .get(lib)
                .cloned()
                .unwrap_or_else(|| alias_key.replace('-', "_")),
            _ => alias_key.replace('-', "_"),
        };
        let merged = match out.remove(&alias) {
            Some(existing) => merge_dep_target(existing, target),
            None => target,
        };
        out.insert(alias, merged);
    }
    out
}

fn classify_dep(
    pkg_root: &Path,
    alias_key: &str,
    spec: &toml::Value,
    ws_deps: Option<&FxHashMap<String, WorkspaceDep>>,
    patches: Option<&Patches>,
    pkg_lib_by_dir: &FxHashMap<PathBuf, PathBuf>,
) -> (CrateDepTarget, bool) {
    let renamed = spec.get("package").and_then(toml::Value::as_str);
    if let Some(rel) = spec.get("path").and_then(toml::Value::as_str) {
        let dir = normalize_path(&pkg_root.join(rel));
        let target = pkg_lib_by_dir.get(&dir).map_or_else(
            || CrateDepTarget::Ambiguous(Vec::new()),
            |lib| CrateDepTarget::Local(lib.clone()),
        );
        return (target, renamed.is_some());
    }
    if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
        let ws_key = renamed.unwrap_or(alias_key);
        let Some(ws_dep) = ws_deps.and_then(|m| m.get(ws_key)) else {
            return (CrateDepTarget::Ambiguous(Vec::new()), renamed.is_some());
        };
        let is_renamed = renamed.is_some() || ws_dep.package.is_some();
        if let Some(ref dir) = ws_dep.path {
            let target = pkg_lib_by_dir.get(dir).map_or_else(
                || CrateDepTarget::Ambiguous(Vec::new()),
                |lib| CrateDepTarget::Local(lib.clone()),
            );
            return (target, is_renamed);
        }
        return (
            classify_non_path_dep(
                ws_dep.package.as_deref().unwrap_or(ws_key),
                patches,
                pkg_lib_by_dir,
            ),
            is_renamed,
        );
    }
    (
        classify_non_path_dep(renamed.unwrap_or(alias_key), patches, pkg_lib_by_dir),
        renamed.is_some(),
    )
}
