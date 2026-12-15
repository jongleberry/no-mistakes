use super::super::modules::ParsedFile;
use super::workspace_deps::RustManifestTarget;
use super::{Manifest, Package};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, PathSet};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub(super) struct Target {
    pub(super) edition: Option<String>,
    pub(super) name: Option<String>,
    pub(super) path: Option<PathBuf>,
}

impl Manifest {
    pub(in super::super) fn record_explicit_targets(
        &self,
        directory: &Path,
        owners: &mut FxHashMap<PathBuf, Option<PathBuf>>,
        external: &mut Vec<(PathBuf, PathBuf)>,
    ) {
        if self
            .package
            .as_ref()
            .and_then(|package| package.name.as_ref())
            .is_none()
        {
            return;
        }
        for target in self
            .lib
            .iter()
            .chain(&self.bin)
            .chain(&self.example)
            .chain(&self.test)
            .chain(&self.bench)
        {
            if let Some(path) = &target.path {
                let path = normalize_path(&directory.join(path));
                if !path.starts_with(directory) {
                    external.push((path.clone(), directory.to_path_buf()));
                }
                super::super::owners::record_owner(owners, path, directory);
            }
        }
    }
}

pub(super) fn library_source(
    owner: &Path,
    target: Option<&Target>,
    name: &str,
    legacy: bool,
    files: &PathSet,
) -> PathBuf {
    if let Some(path) = target.and_then(|target| target.path.as_ref()) {
        return normalize_path(&owner.join(path));
    }
    let standard = crate::config::resolve(owner, Path::new("src/lib.rs"));
    if legacy && target.is_some() && !files.contains(&standard) {
        let fallback = owner.join("src").join(format!("{name}.rs"));
        if files.contains(&fallback) {
            return fallback;
        }
    }
    standard
}

pub(super) fn target_sources(
    owner: &Path,
    directory: &str,
    package: &str,
    target: Target,
    legacy: bool,
    has_library: bool,
    files: &PathSet,
) -> Vec<PathBuf> {
    if let Some(path) = target.path {
        return vec![normalize_path(&owner.join(path))];
    }
    let Some(name) = target.name else {
        return Vec::new();
    };
    let candidates = conventional_targets(owner, directory, package, &name);
    if !legacy
        || candidates
            .iter()
            .filter(|path| files.contains(*path))
            .count()
            == 1
    {
        return candidates;
    }
    let fallback = match directory {
        "src/bin" => {
            let named = (!has_library).then(|| owner.join("src").join(format!("{name}.rs")));
            named
                .into_iter()
                .chain([
                    crate::config::resolve(owner, Path::new("src/main.rs")),
                    crate::config::resolve(owner, Path::new("src/bin/main.rs")),
                ])
                .find(|source| files.contains(source))
        }
        "benches" if name == "bench" => {
            let source = crate::config::resolve(owner, Path::new("src/bench.rs"));
            files.contains(&source).then_some(source)
        }
        _ => None,
    };
    fallback.map_or(candidates, |source| vec![source])
}

pub(super) fn conventional_targets(
    owner: &Path,
    directory: &str,
    package: &str,
    name: &str,
) -> Vec<PathBuf> {
    let base = owner.join(directory).join(name);
    let mut candidates = vec![
        owner.join(directory).join(format!("{name}.rs")),
        base.join("main.rs"),
    ];
    if directory == "src/bin" && name == package {
        candidates.push(crate::config::resolve(owner, Path::new("src/main.rs")));
    }
    candidates
}

pub(in super::super) fn include_inferred_targets(
    packages: &FxHashMap<PathBuf, Package>,
    parsed: &[ParsedFile<'_>],
    roots: &mut PathSet,
    test_roots: &mut PathSet,
) {
    for (file, owner, _) in parsed {
        if let Some(kind) = packages
            .get(*owner)
            .and_then(|package| package.inferred_directory(file, owner))
        {
            roots.insert((*file).clone());
            if kind == "tests" {
                test_roots.insert((*file).clone());
            }
        }
    }
}

pub(super) fn extract_manifest_targets(
    directory: &Path,
    name: &str,
    package: Option<&Package>,
    files: &PathSet,
    raw: &toml::Value,
) -> Vec<RustManifestTarget> {
    let mut out = Vec::new();
    if let Some(lib) = package.and_then(|pkg| pkg.library.as_ref()).filter(|lib| files.contains(*lib)) {
        let enabled = raw.get("lib").and_then(|v| v.get("test")).and_then(toml::Value::as_bool) != Some(false);
        out.push(RustManifestTarget { entry: lib.clone(), flag: "--lib", name: name.to_string(), enabled });
    }
    let add_entries = |out: &mut Vec<RustManifestTarget>, key: &str, flag: &'static str| {
        if let Some(items) = raw.get(key).and_then(toml::Value::as_array) {
            for item in items {
                let Some(tname) = item.get("name").and_then(toml::Value::as_str) else { continue };
                let rel = item.get("path").and_then(toml::Value::as_str);
                let enabled = item.get("test").and_then(toml::Value::as_bool) != Some(false)
                    && item.get("required-features").and_then(toml::Value::as_array).is_none_or(Vec::is_empty);
                let entry = rel
                    .map(|p| normalize_path(&directory.join(p)))
                    .unwrap_or_else(|| {
                        let base = if flag == "--bin" { "src/bin" } else { "tests" };
                        let flat = directory.join(base).join(format!("{tname}.rs"));
                        if files.contains(&flat) { flat } else if flag == "--bin" && tname == name { directory.join("src/main.rs") } else { directory.join(base).join(tname).join("main.rs") }
                    });
                if files.contains(&entry) {
                    out.push(RustManifestTarget { entry, flag, name: tname.to_string(), enabled });
                }
            }
        }
    };
    add_entries(&mut out, "test", "--test");
    add_entries(&mut out, "bin", "--bin");
    let autobins = raw.get("package").and_then(|p| p.get("autobins")).and_then(toml::Value::as_bool) != Some(false);
    let main_entry = directory.join("src/main.rs");
    if autobins && files.contains(&main_entry) && !out.iter().any(|t| t.entry == main_entry) {
        out.push(RustManifestTarget { entry: main_entry, flag: "--bin", name: name.to_string(), enabled: true });
    }
    out
}
