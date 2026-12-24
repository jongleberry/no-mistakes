use super::super::modules::ParsedFile;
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

impl Target {
    pub(super) fn record_displacements(
        &self,
        owner: &Path,
        directory: &str,
        package: &str,
        displaced: &mut PathSet,
    ) {
        // Cargo suppresses automatic binaries before resolving Rust 2015 fallback paths.
        if directory == "src/bin" {
            if let Some(path) = &self.path {
                displaced.insert(normalize_path(&owner.join(path)));
            }
        } else if self.path.is_none() {
            return;
        }
        if let Some(name) = &self.name {
            displaced.extend(conventional_targets(owner, directory, package, name));
        }
    }
}

impl Manifest {
    pub(in super::super) fn record_explicit_targets(
        &self,
        directory: &Path,
        owners: &mut super::super::owners::TargetOwners,
        external: &mut Vec<(PathBuf, PathBuf)>,
    ) {
        for path in self.explicit_target_paths(directory) {
            if !path.starts_with(directory) {
                external.push((path.clone(), directory.to_path_buf()));
            }
            super::super::owners::record_owner(owners, path, directory);
        }
    }

    /// The files this manifest compiles from outside its folder.
    pub(in super::super) fn outside_targets(&self, directory: &Path) -> Vec<PathBuf> {
        let build = self.package.as_ref().and_then(|package| {
            let path = package.build.as_ref()?.as_str()?;
            Some(normalize_path(&directory.join(path)))
        });
        let mut targets = self.explicit_target_paths(directory);
        targets.extend(build);
        targets.retain(|path| !path.starts_with(directory));
        targets
    }

    fn explicit_target_paths(&self, directory: &Path) -> Vec<PathBuf> {
        if self
            .package
            .as_ref()
            .and_then(|package| package.name.as_ref())
            .is_none()
        {
            return Vec::new();
        }
        self.lib
            .iter()
            .chain(&self.bin)
            .chain(&self.example)
            .chain(&self.test)
            .chain(&self.bench)
            .filter_map(|target| target.path.as_ref())
            .map(|path| normalize_path(&directory.join(path)))
            .collect()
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
