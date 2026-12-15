use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) struct WorkspaceDep {
    pub(super) path: Option<PathBuf>,
    pub(super) package: Option<String>,
}

pub(super) fn parse_ws_dep(ws_dir: &Path, val: &toml::Value) -> WorkspaceDep {
    WorkspaceDep {
        path: val
            .get("path")
            .and_then(toml::Value::as_str)
            .map(|rel| normalize_path(&ws_dir.join(rel))),
        package: val
            .get("package")
            .and_then(toml::Value::as_str)
            .map(str::to_string),
    }
}

pub(super) fn find_workspace_root(
    dir: &Path,
    raw: &toml::Value,
    ws_manifests: &PathSet,
) -> Option<PathBuf> {
    if let Some(rel) = raw
        .get("package")
        .and_then(|p| p.get("workspace"))
        .and_then(toml::Value::as_str)
    {
        let cand = normalize_path(&dir.join(rel));
        if ws_manifests.contains(&cand.join("Cargo.toml")) {
            return Some(cand);
        }
    }
    dir.ancestors()
        .find(|anc| ws_manifests.contains(&anc.join("Cargo.toml")))
        .map(Path::to_path_buf)
}

pub(in super::super::super) fn dep_entries(raw: &toml::Value) -> Vec<(&str, &toml::Value)> {
    fn push_table<'a>(out: &mut Vec<(&'a str, &'a toml::Value)>, table: Option<&'a toml::Value>) {
        if let Some(map) = table.and_then(toml::Value::as_table) {
            for (k, v) in map {
                out.push((k.as_str(), v));
            }
        }
    }
    let mut entries = Vec::new();
    for sec in ["dependencies", "dev-dependencies", "build-dependencies"] {
        push_table(&mut entries, raw.get(sec));
    }
    if let Some(targets) = raw.get("target").and_then(toml::Value::as_table) {
        for table in targets.values() {
            for sec in ["dependencies", "dev-dependencies", "build-dependencies"] {
                push_table(&mut entries, table.get(sec));
            }
        }
    }
    entries
}

pub(super) fn resolve_dep_dir(
    dir: &Path,
    alias: &str,
    spec: &toml::Value,
    ws_deps: Option<&FxHashMap<String, WorkspaceDep>>,
    name_to_dir: &FxHashMap<String, PathBuf>,
) -> Option<PathBuf> {
    if let Some(rel) = spec.get("path").and_then(toml::Value::as_str) {
        let resolved = normalize_path(&dir.join(rel));
        return name_to_dir
            .values()
            .any(|d| *d == resolved)
            .then_some(resolved);
    }
    if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
        let raw_pkg = spec
            .get("package")
            .and_then(toml::Value::as_str)
            .unwrap_or(alias);
        let entry = ws_deps?.get(raw_pkg)?;
        if let Some(path) = &entry.path {
            return Some(path.clone());
        }
        let target_name = entry.package.as_deref().unwrap_or(raw_pkg);
        return name_to_dir.get(target_name).cloned();
    }
    None
}

pub(super) fn detect_build_script(
    dir: &Path,
    pkg: &toml::map::Map<String, toml::Value>,
    files: &PathSet,
) -> Option<PathBuf> {
    match pkg.get("build") {
        Some(toml::Value::Boolean(false)) => None,
        Some(toml::Value::String(rel)) => Some(normalize_path(&dir.join(rel))),
        _ => {
            let default = dir.join("build.rs");
            files.contains(&default).then_some(default)
        }
    }
}
