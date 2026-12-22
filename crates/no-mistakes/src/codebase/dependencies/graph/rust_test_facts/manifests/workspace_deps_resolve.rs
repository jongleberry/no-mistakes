use super::workspace_deps::parse::{
    dep_entries, dep_entries_in, find_workspace_root, is_excluded, local_patches, parse_ws_dep,
    resolve_dep_dirs, Patches, WorkspaceDep,
};
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(in super::super) fn workspace_patterns(
    value: &toml::Value,
    key: &str,
) -> Option<globset::GlobSet> {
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
    crate::codebase::dependencies::graph::cargo_member_globset(&patterns)
}

pub(in super::super) struct WorkspaceResolution {
    pub(in super::super) ws_manifests: PathSet,
    pub(in super::super) ws_excludes: FxHashMap<PathBuf, globset::GlobSet>,
    pub(in super::super) ws_deps: FxHashMap<PathBuf, FxHashMap<String, WorkspaceDep>>,
    pub(in super::super) patches: FxHashMap<PathBuf, Patches>,
    pub(in super::super) name_to_dir: FxHashMap<String, Vec<PathBuf>>,
    patch_context_unrepresented: bool,
}

impl WorkspaceResolution {
    pub(in super::super) fn build(raw_manifests: &FxHashMap<PathBuf, toml::Value>) -> Self {
        let mut ws_manifests = PathSet::default();
        let mut ws_excludes = fx_map();
        let mut ws_deps = fx_map();
        let mut patches = fx_map();
        let mut name_to_dir: FxHashMap<String, Vec<PathBuf>> = fx_map();
        for (dir, raw) in raw_manifests {
            if raw.get("patch").is_some() {
                patches.insert(dir.clone(), local_patches(dir, raw));
            }
            if let Some(ws) = raw.get("workspace") {
                ws_manifests.insert(crate::config::resolve(dir, Path::new("Cargo.toml")));
                if let Some(set) = workspace_patterns(raw, "exclude") {
                    ws_excludes.insert(dir.clone(), set);
                }
                if let Some(deps) = ws.get("dependencies").and_then(toml::Value::as_table) {
                    let map = deps
                        .iter()
                        .map(|(k, v)| (k.clone(), parse_ws_dep(dir, v)))
                        .collect();
                    ws_deps.insert(dir.clone(), map);
                }
            }
            if let Some(name) = raw
                .get("package")
                .and_then(|p| p.get("name"))
                .and_then(toml::Value::as_str)
            {
                name_to_dir
                    .entry(name.to_string())
                    .or_default()
                    .push(dir.clone());
            }
        }
        for dirs in name_to_dir.values_mut() {
            dirs.sort();
        }
        let patch_context_unrepresented = patches.iter().any(|(root, patch_map)| {
            patch_map.values().flatten().any(|target| {
                let inside =
                    target.strip_prefix(root).is_ok() && !is_excluded(root, target, &ws_excludes);
                if inside {
                    return false;
                }
                let Some(raw) = raw_manifests.get(target) else {
                    return true;
                };
                dep_entries(raw).into_iter().any(|(alias, spec)| {
                    let dep = parse_ws_dep(target, spec);
                    if dep.path.is_some() {
                        return false;
                    }
                    if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                        return true;
                    }
                    let name = dep.package.as_deref().unwrap_or(alias);
                    patch_map.contains_key(name)
                })
            })
        });
        Self {
            ws_manifests,
            ws_excludes,
            ws_deps,
            patches,
            name_to_dir,
            patch_context_unrepresented,
        }
    }

    pub(in super::super) fn unrepresented_patch_context(&self) -> bool {
        self.patch_context_unrepresented
    }

    pub(in super::super) fn resolve_section_aliases(
        &self,
        dir: &Path,
        raw: &toml::Value,
        sections: &[&str],
        in_scope: impl Fn(&Path) -> bool,
    ) -> (FxHashMap<String, PathBuf>, Vec<PathBuf>) {
        let ws_root = find_workspace_root(dir, raw, &self.ws_manifests, &self.ws_excludes);
        let root = ws_root.as_deref().unwrap_or(dir);
        let ws_map = self.ws_deps.get(root);
        let ws_exc = self.ws_excludes.get(root).map(|set| (root, set));
        let mut aliases = fx_map();
        let mut targets = Vec::new();
        for (alias_key, spec) in dep_entries_in(raw, sections) {
            let candidates = resolve_dep_dirs(
                dir,
                alias_key,
                spec,
                ws_map,
                self.patches.get(root),
                &self.name_to_dir,
                ws_exc,
            );
            let ambiguous = candidates.len() > 1;
            for target_dir in candidates {
                if target_dir == dir || !in_scope(&target_dir) {
                    continue;
                }
                if !ambiguous {
                    aliases.insert(alias_key.replace('-', "_"), target_dir.clone());
                }
                targets.push(target_dir);
            }
        }
        targets.sort();
        targets.dedup();
        (aliases, targets)
    }
}
