use crate::codebase::dependencies::graph::rust_test_facts::default_features::ConditionalTargets;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

#[path = "workspace_deps_parse.rs"]
mod parse;
pub(in super::super) use parse::dep_entries;
use parse::{detect_build_script, find_workspace_root, parse_ws_dep, resolve_dep_dirs};

#[derive(Clone, Default)]
pub struct RustPackageMeta {
    pub name: String,
    pub library_name: String,
    pub manifest_path: PathBuf,
    pub build_script: Option<PathBuf>,
    pub proc_macro: bool,
    pub dep_aliases: FxHashMap<String, PathBuf>,
    pub targets: Vec<RustManifestTarget>,
    pub conditional: ConditionalTargets,
}

#[derive(Clone)]
pub struct RustManifestTarget {
    pub entry: PathBuf,
    pub flag: &'static str,
    pub name: String,
    pub enabled: bool,
}

#[derive(Default)]
pub struct WorkspaceDepGraph {
    pub packages: FxHashMap<PathBuf, RustPackageMeta>,
    pub reverse_deps: FxHashMap<PathBuf, Vec<PathBuf>>,
    pub workspace_manifests: PathSet,
    pub ambiguous_dependencies: PathSet,
    pub empty_virtual_workspaces: PathSet,
    pub dependency_overrides: bool,
}

impl WorkspaceDepGraph {
    pub(in super::super) fn collect(
        raw_manifests: &FxHashMap<PathBuf, toml::Value>,
        packages: &FxHashMap<PathBuf, super::Package>,
        files: &PathSet,
    ) -> Self {
        let mut graph = Self::default();
        let mut patches = fx_map();
        let mut workspace_deps: FxHashMap<PathBuf, FxHashMap<String, parse::WorkspaceDep>> =
            fx_map();
        let mut name_to_dir: FxHashMap<String, PathBuf> = fx_map();
        for (dir, raw) in raw_manifests {
            if raw.get("patch").is_some() {
                patches.insert(dir.clone(), parse::local_patches(dir, raw));
            }
            // Overrides can redirect version-only dependencies to local crates
            // without adding a path edge to the workspace graph.
            graph.dependency_overrides |=
                raw.get("patch").is_some() || raw.get("replace").is_some();
            if let Some(ws) = raw.get("workspace") {
                if raw.get("package").is_none()
                    && ws
                        .get("members")
                        .is_none_or(|members| members.as_array().is_some_and(Vec::is_empty))
                {
                    graph
                        .empty_virtual_workspaces
                        .insert(crate::config::resolve(dir, Path::new("Cargo.toml")));
                }
                graph
                    .workspace_manifests
                    .insert(crate::config::resolve(dir, Path::new("Cargo.toml")));
                if let Some(deps) = ws.get("dependencies").and_then(toml::Value::as_table) {
                    let map = deps
                        .iter()
                        .map(|(k, v)| (k.clone(), parse_ws_dep(dir, v)))
                        .collect();
                    workspace_deps.insert(dir.clone(), map);
                }
            }
            if let Some(pkg) = raw.get("package").and_then(toml::Value::as_table) {
                if let Some(name) = pkg.get("name").and_then(toml::Value::as_str) {
                    name_to_dir.insert(name.to_string(), dir.clone());
                    let library_name = raw
                        .get("lib")
                        .and_then(|l| l.get("name"))
                        .and_then(toml::Value::as_str)
                        .unwrap_or(name)
                        .replace('-', "_");
                    let proc_macro = raw
                        .get("lib")
                        .and_then(|l| l.get("proc-macro"))
                        .and_then(toml::Value::as_bool)
                        == Some(true);
                    let (targets, conditional) = super::targets_extract::extract_manifest_targets(
                        dir,
                        name,
                        packages.get(dir),
                        files,
                        raw,
                    );
                    graph.packages.insert(
                        dir.clone(),
                        RustPackageMeta {
                            name: name.to_string(),
                            library_name,
                            manifest_path: crate::config::resolve(dir, Path::new("Cargo.toml")),
                            build_script: detect_build_script(dir, pkg, files),
                            proc_macro,
                            dep_aliases: fx_map(),
                            targets,
                            conditional,
                        },
                    );
                }
            }
        }
        for (dir, raw) in raw_manifests {
            if !graph.packages.contains_key(dir) {
                continue;
            }
            let ws_root = find_workspace_root(dir, raw, &graph.workspace_manifests);
            let root = ws_root.as_ref().unwrap_or(dir);
            let ws_map = workspace_deps.get(root);
            if let Some(root) = &ws_root {
                graph
                    .empty_virtual_workspaces
                    .remove(&crate::config::resolve(root, Path::new("Cargo.toml")));
            }
            let mut aliases = fx_map();
            for (alias_key, spec) in dep_entries(raw) {
                let candidates = resolve_dep_dirs(
                    dir,
                    alias_key,
                    spec,
                    ws_map,
                    patches.get(root),
                    &name_to_dir,
                );
                // A single import edge cannot represent several possible versions.
                // Keep every reverse edge and widen edits to any candidate.
                let ambiguous = candidates.len() > 1;
                for target_dir in candidates {
                    if target_dir == *dir || !graph.packages.contains_key(&target_dir) {
                        continue;
                    }
                    if ambiguous {
                        graph.ambiguous_dependencies.insert(target_dir.clone());
                    } else {
                        aliases.insert(alias_key.replace('-', "_"), target_dir.clone());
                    }
                    let revs = graph.reverse_deps.entry(target_dir).or_default();
                    if !revs.contains(dir) {
                        revs.push(dir.clone());
                    }
                }
            }
            if let Some(meta) = graph.packages.get_mut(dir) {
                meta.dep_aliases = aliases;
            }
        }
        for revs in graph.reverse_deps.values_mut() {
            revs.sort();
        }
        graph
    }

    pub fn transitive_dependents(&self, dir: &Path) -> Vec<PathBuf> {
        let mut visited = PathSet::default();
        let mut queue = VecDeque::new();
        visited.insert(dir.to_path_buf());
        queue.push_back(dir.to_path_buf());
        while let Some(curr) = queue.pop_front() {
            if let Some(revs) = self.reverse_deps.get(&curr) {
                for next in revs {
                    if visited.insert(next.clone()) {
                        queue.push_back(next.clone());
                    }
                }
            }
        }
        let mut out: Vec<_> = visited.into_iter().collect();
        out.sort();
        out
    }
}

// Cargo enrolls in-tree path dependencies even if they are absent from members.
// Resolve inherited specs relative to the workspace that declared them.
pub(in super::super) fn member_paths(
    root: &Path,
    workspace: &toml::Value,
    directory: &Path,
    manifest: &toml::Value,
) -> Vec<PathBuf> {
    dep_entries(manifest)
        .into_iter()
        .filter_map(|(alias, spec)| {
            if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                let inherited = workspace.get("dependencies")?.get(alias)?;
                parse_ws_dep(root, inherited).path
            } else {
                parse_ws_dep(directory, spec).path
            }
        })
        .collect()
}

// A renamed dependency can replace the standard crate in the extern prelude.
pub(in super::super) fn binds_std(manifest: &toml::Value) -> bool {
    dep_entries(manifest).iter().any(|(name, _)| *name == "std")
}
