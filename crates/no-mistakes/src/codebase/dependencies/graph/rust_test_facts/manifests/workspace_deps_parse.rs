use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(in super::super::super) struct WorkspaceDep {
    pub(in super::super::super) path: Option<PathBuf>,
    pub(in super::super::super) package: Option<String>,
}

pub(in super::super::super) fn parse_ws_dep(ws_dir: &Path, val: &toml::Value) -> WorkspaceDep {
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

pub(in super::super::super) fn is_excluded(
    ws_dir: &Path,
    dir: &Path,
    ws_excludes: &FxHashMap<PathBuf, globset::GlobSet>,
) -> bool {
    ws_excludes.get(ws_dir).is_some_and(|set| {
        dir.strip_prefix(ws_dir)
            .is_ok_and(|rel| !rel.as_os_str().is_empty() && set.is_match(rel))
    })
}

pub(in super::super::super) fn find_workspace_root(
    dir: &Path,
    raw: &toml::Value,
    ws_manifests: &PathSet,
    ws_excludes: &FxHashMap<PathBuf, globset::GlobSet>,
) -> Option<PathBuf> {
    if let Some(rel) = raw
        .get("package")
        .and_then(|p| p.get("workspace"))
        .and_then(toml::Value::as_str)
    {
        let cand = normalize_path(&dir.join(rel));
        if ws_manifests.contains(&cand.join("Cargo.toml")) && !is_excluded(&cand, dir, ws_excludes)
        {
            return Some(cand);
        }
    }
    dir.ancestors()
        .find(|anc| {
            ws_manifests.contains(&anc.join("Cargo.toml")) && !is_excluded(anc, dir, ws_excludes)
        })
        .map(Path::to_path_buf)
}

pub(in super::super::super) fn dep_entries(raw: &toml::Value) -> Vec<(&str, &toml::Value)> {
    dep_entries_in(
        raw,
        &["dependencies", "dev-dependencies", "build-dependencies"],
    )
}

pub(in super::super::super) fn dep_entries_in<'a>(
    raw: &'a toml::Value,
    sections: &[&str],
) -> Vec<(&'a str, &'a toml::Value)> {
    fn push_table<'a>(out: &mut Vec<(&'a str, &'a toml::Value)>, table: Option<&'a toml::Value>) {
        if let Some(map) = table.and_then(toml::Value::as_table) {
            for (k, v) in map {
                out.push((k.as_str(), v));
            }
        }
    }
    let mut entries = Vec::new();
    for sec in sections {
        push_table(&mut entries, raw.get(*sec));
    }
    if let Some(targets) = raw.get("target").and_then(toml::Value::as_table) {
        for table in targets.values() {
            for sec in sections {
                push_table(&mut entries, table.get(*sec));
            }
        }
    }
    entries
}

pub(in super::super::super) type Patches = FxHashMap<String, Vec<PathBuf>>;

// Only path patches are represented as local dependency edges. Any other
// patch spelling can hide a dependency rewrite Cargo performs later.
pub(in super::super::super) fn unresolved_patch(raw: &toml::Value) -> bool {
    raw.get("patch")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(toml::map::Map::values)
        .any(|source| {
            source.as_table().is_none_or(|entries| {
                entries
                    .values()
                    .any(|spec| spec.get("path").and_then(toml::Value::as_str).is_none())
            })
        })
}

// Cargo selects a compatible version and source at resolution time. Keep every
// local candidate for reverse reachability when we cannot make that choice.
pub(in super::super::super) fn local_patches(root: &Path, raw: &toml::Value) -> Patches {
    let mut patches = Patches::default();
    for (_, source) in raw
        .get("patch")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flatten()
    {
        for (alias, spec) in source.as_table().into_iter().flatten() {
            let dep = parse_ws_dep(root, spec);
            if let Some(path) = dep.path {
                patches
                    .entry(dep.package.unwrap_or_else(|| alias.clone()))
                    .or_default()
                    .push(path);
            }
        }
    }
    patches
}

pub(in super::super::super) fn resolve_dep_dirs(
    dir: &Path,
    alias: &str,
    spec: &toml::Value,
    ws_deps: Option<&FxHashMap<String, WorkspaceDep>>,
    patches: Option<&Patches>,
    name_to_dir: &FxHashMap<String, Vec<PathBuf>>,
    ws_root_exclude: Option<(&Path, &globset::GlobSet)>,
) -> Vec<PathBuf> {
    let inherited = spec.get("workspace").and_then(toml::Value::as_bool) == Some(true);
    let direct = parse_ws_dep(dir, spec);
    let ws_key = direct.package.as_deref().unwrap_or(alias);
    let dep = if inherited {
        ws_deps.and_then(|deps| deps.get(ws_key)).unwrap_or(&direct)
    } else {
        &direct
    };
    if let Some(path) = &dep.path {
        return vec![path.clone()];
    }
    let name = dep.package.as_deref().unwrap_or(ws_key);
    if let Some(paths) = patches.and_then(|map| map.get(name)) {
        return paths.clone();
    }
    if inherited {
        return name_to_dir
            .get(name)
            .into_iter()
            .flatten()
            .filter(|cand| {
                ws_root_exclude.is_none_or(|(ws_dir, set)| {
                    cand.strip_prefix(ws_dir)
                        .map_or(true, |rel| rel.as_os_str().is_empty() || !set.is_match(rel))
                })
            })
            .cloned()
            .collect();
    }
    Vec::new()
}

pub(in super::super::super) fn detect_build_script(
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

pub(super) fn empty_virtual(raw: &toml::Value, ws: &toml::Value) -> bool {
    raw.get("package").is_none()
        && ws
            .get("members")
            .is_none_or(|members| members.as_array().is_some_and(Vec::is_empty))
}

// A renamed dependency can replace the standard crate in the extern prelude.
pub(in super::super::super) fn binds_std(manifest: &toml::Value) -> bool {
    dep_entries(manifest).iter().any(|(name, _)| *name == "std")
}
