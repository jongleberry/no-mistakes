use super::resolve_cargo_manifest::{merge_dep_target, merge_target_deps, read_manifest};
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
    let mut lib_name_by_path: FxHashMap<PathBuf, String> = fx_map();
    let mut target_info: FxHashMap<PathBuf, TargetInfo> = fx_map();

    for pkg_root in &sorted {
        let parsed = read_manifest(pkg_root, &file_set, sources, &mut target_info, parse_errors);
        if let Some(ref lib) = parsed.lib_path {
            pkg_lib_by_dir.insert((*pkg_root).clone(), lib.clone());
            lib_name_by_path.insert(lib.clone(), parsed.lib_name.clone());
        }
        parsed_manifests.push(parsed);
    }

    let norm_root = normalize_path(root);
    let overridden = has_repo_cargo_override(&norm_root, &sorted, sources, parse_errors);
    let mut ws_cache: FxHashMap<PathBuf, Option<WorkspaceInfo>> = fx_map();
    let mut packages: FxHashMap<PathBuf, PackageDeps> = fx_map();

    for pm in parsed_manifests {
        let Some(raw) = pm.raw.as_ref() else {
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
        let ws = find_workspace(
            &norm_root,
            &pm.pkg_root,
            raw,
            sources,
            &mut ws_cache,
            parse_errors,
        );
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
            &lib_name_by_path,
        );
        let build_deps = collect_deps(
            &pm.pkg_root,
            raw,
            &["build-dependencies"],
            ws_deps,
            patches,
            &pkg_lib_by_dir,
            &lib_name_by_path,
        );
        packages.insert(
            pm.pkg_root,
            PackageDeps {
                lib_name: pm.lib_name,
                lib_path: pm.lib_path,
                manifest_ok: !overridden,
                deps,
                build_deps,
            },
        );
    }
    (packages, target_info)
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
            return candidate(pkg.deps.get(head).cloned(), pkg.manifest_ok, is_std);
        }
        let results = crates
            .iter()
            .filter_map(|(_, target_root)| self.target_crate_dep(target_root, head, is_std))
            .collect();
        merge_target_deps(results)
    }

    fn target_crate_dep(
        &self,
        target_root: &Path,
        head: &str,
        is_std: bool,
    ) -> Option<Option<CrateDepTarget>> {
        let info = self.target_info.get(target_root)?;
        let pkg = self.packages.get(&info.pkg_root)?;
        let entry = match info.kind {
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
        };
        Some(candidate(entry, pkg.manifest_ok, is_std))
    }
}

// Overrides weaken a declared path to a possible caller. Keep its root so
// resolve_paths can attach uncertain references to the matching functions.
fn candidate(
    entry: Option<CrateDepTarget>,
    reliable: bool,
    is_std: bool,
) -> Option<CrateDepTarget> {
    if reliable {
        return entry;
    }
    let unknown = CrateDepTarget::Ambiguous(Vec::new());
    entry
        .map(|dep| merge_dep_target(dep, unknown.clone()))
        .or_else(|| (!is_std).then_some(unknown))
}
