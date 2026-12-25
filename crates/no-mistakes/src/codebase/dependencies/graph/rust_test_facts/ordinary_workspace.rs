#[path = "ordinary_workspace_load.rs"]
mod load;
#[path = "ordinary_reach.rs"]
mod reach;
use super::manifests::workspace_deps::parse::{detect_build_script, is_excluded};
use super::manifests::workspace_deps_resolve::{workspace_patterns, WorkspaceResolution};
use super::manifests::Package;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use load::{borrowed_targets, load_manifests, other_manifests, package_display_name};
use load::{nearest, package_dirs};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct OrdinaryWorkspace {
    pub(crate) target_roots: PathSet,
    /// Targets that the manifest in a folder takes from another package, or from
    /// no package.
    pub(crate) borrowed_targets: Vec<(PathBuf, PathBuf)>,
    /// The folder of every package in the inventory, listed or not.
    pub(crate) package_dirs: PathSet,
    pub(crate) packages: FxHashMap<PathBuf, OrdinaryPackage>,
    pub(crate) excluded_dirs: Vec<PathBuf>,
    pub(crate) failed_manifests: PathSet,
    /// `None` when a Cargo config can redirect any dependency.
    pub(crate) closures: Option<reach::Closures>,
}

pub(crate) struct OrdinaryPackage {
    pub(crate) name: String,
    pub(crate) library_name: String,
    pub(crate) library: Option<PathBuf>,
    pub(crate) build_script: Option<PathBuf>,
    pub(crate) dep_aliases: FxHashMap<String, PathBuf>,
    pub(crate) build_dep_aliases: FxHashMap<String, PathBuf>,
    pub(crate) dep_packages: Vec<PathBuf>,
    /// The dependency closure, or `None` when it cannot be proven.
    pub(crate) reachable: Option<PathSet>,
}

impl OrdinaryWorkspace {
    pub(crate) fn owner_dir<'a>(&self, path: &'a Path) -> Option<&'a Path> {
        path.ancestors()
            .find(|anc| self.packages.contains_key(*anc))
    }

    /// The package that holds `path`. Unlike `owner_dir`, this counts a nested
    /// package that is not listed.
    pub(crate) fn package_dir<'a>(&self, path: &'a Path) -> Option<&'a Path> {
        nearest(&self.package_dirs, path)
    }

    pub(crate) fn is_excluded_file(&self, path: &Path) -> bool {
        self.excluded_dirs.iter().any(|dir| path.starts_with(dir))
    }
}

pub(crate) fn ordinary_workspace(
    root: &Path,
    all_files: &[PathBuf],
    configured_roots: &[PathBuf],
    configured_names: &[String],
    sources: &SourceStore,
) -> OrdinaryWorkspace {
    if configured_roots.is_empty() {
        return OrdinaryWorkspace::default();
    }
    let (mut manifests, mut raw, failed_manifests) =
        load_manifests(root, all_files, configured_roots, sources);
    if manifests.is_empty() {
        return OrdinaryWorkspace {
            failed_manifests,
            ..Default::default()
        };
    }
    let others = other_manifests(all_files, &raw, &failed_manifests, sources);
    let package_dirs = package_dirs(raw.iter().chain(&others.0));
    let borrowed_targets = borrowed_targets(raw.iter().chain(&others.0), &package_dirs);
    let ws_excludes: FxHashMap<PathBuf, globset::GlobSet> = raw
        .iter()
        .filter_map(|(dir, val)| Some((dir.clone(), workspace_patterns(val, "exclude")?)))
        .collect();
    let mut excluded_dirs: Vec<PathBuf> = manifests
        .keys()
        .filter(|dir| {
            configured_roots.iter().any(|r| dir.starts_with(r))
                && configured_roots.iter().all(|r| r != *dir)
                && ws_excludes
                    .keys()
                    .any(|ws_dir| is_excluded(ws_dir, dir, &ws_excludes))
        })
        .cloned()
        .collect();
    excluded_dirs.sort();
    for dir in &excluded_dirs {
        manifests.remove(dir);
        raw.remove(dir);
    }
    let rust_inventory: PathSet = all_files
        .iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("rs"))
        .filter(|p| configured_roots.iter().any(|r| p.starts_with(r)))
        .filter(|p| !excluded_dirs.iter().any(|ex| p.starts_with(ex)))
        .cloned()
        .collect();
    let inherited_editions: FxHashMap<_, _> = manifests
        .iter()
        .filter_map(|(dir, manifest)| {
            let ws = match manifest.workspace_path(dir) {
                Some(path) => manifests.get(&path),
                None => dir
                    .ancestors()
                    .filter_map(|anc| manifests.get(anc))
                    .find(|m| m.is_workspace()),
            };
            Some((dir.clone(), ws?.workspace_edition()?.to_owned()))
        })
        .collect();
    let mut crates: FxHashMap<PathBuf, Package> = fx_map();
    let (mut roots, mut tests) = (PathSet::default(), PathSet::default());
    for (dir, manifest) in manifests {
        if !configured_roots.iter().any(|r| dir.starts_with(r)) {
            continue;
        }
        let inherited = inherited_editions.get(&dir).map(String::as_str);
        if let Some(pkg) =
            manifest.package(&dir, inherited, &rust_inventory, &mut roots, &mut tests)
        {
            crates.insert(dir, pkg);
        }
    }
    for file in &rust_inventory {
        if let Some((dir, package)) = file.ancestors().find_map(|dir| crates.get_key_value(dir)) {
            if package.inferred_directory(file, dir).is_some() {
                roots.insert(file.clone());
            }
        }
    }
    let res = WorkspaceResolution::build(&raw);
    // A Cargo config override can redirect any dependency of any package.
    let redirected = super::cargo_config::overrides(root, raw.keys(), sources);
    let closures = (!redirected).then(|| reach::Closures {
        root: root.to_path_buf(),
        others,
        raw: raw.clone(),
        failed: failed_manifests.clone(),
    });
    let dirs: Vec<_> = crates.keys().collect();
    let reachable = closures.as_ref().map(|closures| closures.of(&dirs));
    let mut reachable = reachable.unwrap_or_default();
    let mut packages = fx_map();
    for (dir, pkg) in &crates {
        let Some(raw_val) = raw.get(dir) else {
            continue;
        };
        let build_script = raw_val
            .get("package")
            .and_then(toml::Value::as_table)
            .and_then(|table| detect_build_script(dir, table, &rust_inventory));
        let (dep_aliases, mut dep_packages) =
            res.resolve_section_aliases(dir, raw_val, &["dependencies", "dev-dependencies"], |t| {
                crates.contains_key(t)
            });
        let (build_dep_aliases, build_targets) =
            res.resolve_section_aliases(dir, raw_val, &["build-dependencies"], |t| {
                crates.contains_key(t)
            });
        if build_script.is_some() {
            dep_packages.extend(build_targets);
            dep_packages.sort();
            dep_packages.dedup();
        }
        packages.insert(
            dir.clone(),
            OrdinaryPackage {
                name: package_display_name(root, dir, configured_roots, configured_names),
                library_name: pkg.library_name.clone(),
                library: pkg
                    .library
                    .as_ref()
                    .filter(|p| rust_inventory.contains(*p))
                    .cloned(),
                build_script,
                dep_aliases,
                build_dep_aliases,
                dep_packages,
                reachable: reachable.remove(dir),
            },
        );
    }
    OrdinaryWorkspace {
        target_roots: roots,
        borrowed_targets,
        package_dirs,
        packages,
        excluded_dirs,
        failed_manifests,
        closures,
    }
}
