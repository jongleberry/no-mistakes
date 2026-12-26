use super::manifests::workspace_deps::parse::detect_build_script;
use super::manifests::{Manifest, Package};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use no_mistakes_testing_engine::test_no_skips::RustModuleRootKind;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) struct CargoTargetRoots {
    root: PathBuf,
    packages: FxHashMap<PathBuf, Package>,
    explicit_roots: PathSet,
    failed_manifests: BTreeMap<PathBuf, (PathBuf, String)>,
}

impl CargoTargetRoots {
    pub(crate) fn manifest_error(&self, path: &Path) -> Option<(&Path, &str)> {
        let normalized = normalize_path(path);
        normalized.ancestors().skip(1).find_map(|dir| {
            self.failed_manifests
                .get(dir)
                .map(|(manifest, error)| (manifest.as_path(), error.as_str()))
        })
    }

    pub(crate) fn classify(&self, path: &Path) -> RustModuleRootKind {
        if path.ends_with("mod.rs") {
            return RustModuleRootKind::TargetRoot;
        }
        self.target_kind(path)
    }

    pub(crate) fn owner<'a>(&'a self, path: &'a Path) -> &'a Path {
        path.ancestors()
            .find(|dir| self.packages.contains_key(*dir))
            .unwrap_or(&self.root)
    }

    pub(crate) fn target_kind(&self, path: &Path) -> RustModuleRootKind {
        let normalized = normalize_path(path);
        if self.explicit_roots.contains(&normalized) {
            return RustModuleRootKind::TargetRoot;
        }
        let owner = self.owner(&normalized);
        if let Some(package) = self.packages.get(owner) {
            return if package.inferred_directory(&normalized, owner).is_some() {
                RustModuleRootKind::TargetRoot
            } else {
                RustModuleRootKind::Submodule
            };
        }
        if is_cargo_auto_target(&normalized, &self.root) {
            RustModuleRootKind::TargetRoot
        } else {
            RustModuleRootKind::Standalone
        }
    }
}

pub(crate) fn cargo_target_roots(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
) -> CargoTargetRoots {
    let normalized_root = normalize_path(root);
    let rust_inventory: PathSet = files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .map(|path| normalize_path(path))
        .collect();
    let (manifests, raw, failed_manifests) = load_manifests(&normalized_root, files, sources);
    let inherited_editions: FxHashMap<PathBuf, String> = manifests
        .iter()
        .filter_map(|(dir, manifest)| {
            Some((
                dir.clone(),
                inherited_edition(dir, manifest, &manifests)?.to_owned(),
            ))
        })
        .collect();
    let mut packages = fx_map();
    let mut explicit_roots = PathSet::default();
    let mut ignored_tests = PathSet::default();
    for (dir, manifest) in manifests {
        let inherited = inherited_editions.get(&dir).map(String::as_str);
        if let Some(pkg) = manifest.package(
            &dir,
            inherited,
            &rust_inventory,
            &mut explicit_roots,
            &mut ignored_tests,
        ) {
            if let Some(build_script) = raw
                .get(&dir)
                .and_then(|val| val.get("package"))
                .and_then(toml::Value::as_table)
                .and_then(|table| detect_build_script(&dir, table, &rust_inventory))
            {
                explicit_roots.insert(build_script);
            }
            packages.insert(dir, pkg);
        }
    }
    CargoTargetRoots {
        root: normalized_root,
        packages,
        explicit_roots,
        failed_manifests,
    }
}

type LoadedManifests = (
    FxHashMap<PathBuf, Manifest>,
    FxHashMap<PathBuf, toml::Value>,
    BTreeMap<PathBuf, (PathBuf, String)>,
);

fn load_manifests(root: &Path, files: &[PathBuf], sources: &SourceStore) -> LoadedManifests {
    let mut queue: Vec<PathBuf> = files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("Cargo.toml"))
        .map(|path| normalize_path(path))
        .collect();
    let (mut visited, mut manifests, mut raw) = (BTreeSet::new(), fx_map(), fx_map());
    let mut failed_manifests = BTreeMap::new();
    while let Some(path) = queue.pop() {
        if !visited.insert(path.clone()) {
            continue;
        }
        let source = match sources.read_path(&path) {
            Ok(source) => source,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    if let Some(dir) = path.parent() {
                        failed_manifests
                            .insert(dir.to_path_buf(), (path.clone(), error.to_string()));
                    }
                }
                continue;
            }
        };
        let Some((val, manifest, dir)) = parse_manifest(&path, &source) else {
            continue;
        };
        if let Some(ws_dir) = manifest.workspace_path(dir) {
            if ws_dir.starts_with(root) {
                queue.push(ws_dir.join("Cargo.toml"));
            }
        }
        manifests.insert(dir.to_path_buf(), manifest);
        raw.insert(dir.to_path_buf(), val);
    }
    (manifests, raw, failed_manifests)
}

fn parse_manifest<'a>(path: &'a Path, source: &str) -> Option<(toml::Value, Manifest, &'a Path)> {
    let val = toml::from_str::<toml::Value>(source).ok()?;
    let manifest = Manifest::deserialize(val.clone()).ok()?;
    Some((val, manifest, path.parent()?))
}

fn inherited_edition<'a>(
    dir: &Path,
    manifest: &Manifest,
    manifests: &'a FxHashMap<PathBuf, Manifest>,
) -> Option<&'a str> {
    let workspace = match manifest.workspace_path(dir) {
        Some(path) => manifests.get(&path),
        None => dir
            .ancestors()
            .filter_map(|anc| manifests.get(anc))
            .find(|m| m.is_workspace()),
    };
    workspace?.workspace_edition()
}

fn is_cargo_auto_target(path: &Path, package_root: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(package_root) else {
        return false;
    };
    let parts: Vec<&str> = rel.iter().filter_map(|part| part.to_str()).collect();
    if parts.len() != rel.components().count() {
        return false;
    }
    match parts.as_slice() {
        ["build.rs"] | ["src", "lib.rs" | "main.rs"] => true,
        ["src", "bin", file] | ["tests" | "examples" | "benches", file] => file.ends_with(".rs"),
        ["src", "bin", _, "main.rs"] | ["tests" | "examples" | "benches", _, "main.rs"] => true,
        _ => false,
    }
}
