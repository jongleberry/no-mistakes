use super::resolve_cargo_manifest::read_manifest;
use super::resolve_cargo_workspace::{
    collect_deps, find_workspace, has_repo_cargo_override, WorkspaceInfo,
};
use super::types::RustFileInvocations;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetKind {
    Lib,
    BuildScript,
    Other,
}

#[derive(Debug, Clone)]
pub(super) struct TargetInfo {
    pub name: String,
    pub pkg_root: PathBuf,
    pub kind: TargetKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CrateDepTarget {
    Local(PathBuf),
    External(String),
    Ambiguous(Vec<PathBuf>),
}

#[derive(Debug, Clone, Default)]
pub(super) struct PackageDeps {
    pub lib_name: String,
    pub lib_path: Option<PathBuf>,
    pub manifest_ok: bool,
    pub deps: FxHashMap<String, CrateDepTarget>,
    pub build_deps: FxHashMap<String, CrateDepTarget>,
}

pub(super) fn discover_package_deps(
    root: &Path,
    package_roots: &[PathBuf],
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    sources: &SourceStore,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> (
    FxHashMap<PathBuf, PackageDeps>,
    FxHashMap<PathBuf, TargetInfo>,
) {
    let mut sorted: Vec<&PathBuf> = package_roots.iter().collect();
    sorted.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    let file_set: PathSet = files.keys().cloned().collect();
    let mut parsed_manifests = Vec::with_capacity(sorted.len());
    let mut pkg_lib_by_dir: FxHashMap<PathBuf, PathBuf> = fx_map();
    let mut target_info: FxHashMap<PathBuf, TargetInfo> = fx_map();

    for pkg_root in &sorted {
        let parsed = read_manifest(pkg_root, &file_set, sources, &mut target_info, parse_errors);
        if let Some(ref lib) = parsed.lib_path {
            pkg_lib_by_dir.insert((*pkg_root).clone(), lib.clone());
        }
        parsed_manifests.push(parsed);
    }

    let norm_root = normalize_path(root);
    let overridden = has_repo_cargo_override(&norm_root, &sorted, sources);
    let mut ws_cache: FxHashMap<PathBuf, Option<WorkspaceInfo>> = fx_map();
    let mut packages: FxHashMap<PathBuf, PackageDeps> = fx_map();

    for pm in parsed_manifests {
        let Some(raw) = pm.raw.as_ref().filter(|_| !overridden) else {
            packages.insert(
                pm.pkg_root,
                PackageDeps {
                    lib_name: pm.lib_name,
                    lib_path: pm.lib_path,
                    manifest_ok: false,
                    ..Default::default()
                },
            );
            continue;
        };
        let ws = find_workspace(&norm_root, &pm.pkg_root, raw, sources, &mut ws_cache);
        let own_patches = raw.get("patch").map(|_| {
            super::super::manifests::workspace_deps::parse::local_patches(&pm.pkg_root, raw)
        });
        let patches = ws.map(|w| &w.patches).or(own_patches.as_ref());
        let ws_deps = ws.map(|w| &w.deps);
        let deps = collect_deps(
            &pm.pkg_root,
            raw,
            &["dependencies", "dev-dependencies"],
            ws_deps,
            patches,
            &pkg_lib_by_dir,
        );
        let build_deps = collect_deps(
            &pm.pkg_root,
            raw,
            &["build-dependencies"],
            ws_deps,
            patches,
            &pkg_lib_by_dir,
        );
        packages.insert(
            pm.pkg_root,
            PackageDeps {
                lib_name: pm.lib_name,
                lib_path: pm.lib_path,
                manifest_ok: true,
                deps,
                build_deps,
            },
        );
    }
    (packages, target_info)
}

pub(super) fn merge_dep_target(left: CrateDepTarget, right: CrateDepTarget) -> CrateDepTarget {
    if left == right {
        return left;
    }
    let mut libs = Vec::new();
    for item in [left, right] {
        match item {
            CrateDepTarget::Local(p) => libs.push(p),
            CrateDepTarget::Ambiguous(ps) => libs.extend(ps),
            CrateDepTarget::External(_) => {}
        }
    }
    libs.sort();
    libs.dedup();
    CrateDepTarget::Ambiguous(libs)
}

impl super::resolve_index::RustCallIndex<'_> {
    pub(super) fn lookup_crate_dep(&self, file: &Path, head: &str) -> Option<CrateDepTarget> {
        let is_std = matches!(head, "std" | "core" | "alloc" | "proc_macro");
        let crates = self.file_crates.get(file).map(Vec::as_slice).unwrap_or(&[]);
        if crates.is_empty() {
            let pkg = self
                .packages
                .iter()
                .filter(|(dir, _)| file.starts_with(dir))
                .max_by_key(|(dir, _)| dir.components().count())
                .map(|(_, pkg)| pkg)?;
            if !pkg.manifest_ok {
                return (!is_std).then(|| CrateDepTarget::Ambiguous(Vec::new()));
            }
            return pkg.deps.get(head).cloned();
        }
        let mut results = Vec::with_capacity(crates.len());
        for (_, target_root) in crates {
            let Some(info) = self.target_info.get(target_root) else {
                continue;
            };
            let Some(pkg) = self.packages.get(&info.pkg_root) else {
                continue;
            };
            let entry = if !pkg.manifest_ok {
                (!is_std).then(|| CrateDepTarget::Ambiguous(Vec::new()))
            } else {
                match info.kind {
                    TargetKind::BuildScript => pkg.build_deps.get(head).cloned(),
                    TargetKind::Lib => pkg.deps.get(head).cloned(),
                    TargetKind::Other => {
                        let own = (pkg.lib_name == head)
                            .then(|| pkg.lib_path.clone().map(CrateDepTarget::Local))
                            .flatten();
                        match (pkg.deps.get(head).cloned(), own) {
                            (Some(dep), Some(own)) => Some(merge_dep_target(dep, own)),
                            (dep, own) => dep.or(own),
                        }
                    }
                }
            };
            results.push(entry);
        }
        if results.iter().all(Option::is_none) {
            return None;
        }
        let first = results.first().cloned().flatten();
        if first.is_some() && results.iter().all(|r| *r == first) {
            return first;
        }
        let mut merged = CrateDepTarget::Ambiguous(Vec::new());
        for item in results.into_iter().flatten() {
            merged = merge_dep_target(merged, item);
        }
        Some(merged)
    }
}
