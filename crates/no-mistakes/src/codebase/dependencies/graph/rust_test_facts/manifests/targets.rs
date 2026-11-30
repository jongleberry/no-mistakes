use super::{Manifest, Target};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

impl Manifest {
    pub(in super::super) fn record_explicit_targets(
        &self,
        directory: &Path,
        owners: &mut FxHashMap<PathBuf, Option<PathBuf>>,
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
                owners
                    .entry(path)
                    .and_modify(|owner| {
                        if owner.as_deref() != Some(directory) {
                            *owner = None;
                        }
                    })
                    .or_insert_with(|| Some(directory.to_path_buf()));
            }
        }
    }
}

pub(super) fn target_sources(
    owner: &Path,
    directory: &str,
    package: &str,
    target: Target,
    legacy: bool,
    files: &PathSet,
) -> Vec<PathBuf> {
    if let Some(path) = target.path {
        return vec![normalize_path(&owner.join(path))];
    }
    let Some(name) = target.name else {
        return Vec::new();
    };
    let mut candidates = conventional_targets(owner, directory, package, &name);
    if legacy && directory == "src/bin" && !candidates.iter().any(|path| files.contains(path)) {
        candidates.push(owner.join("src/main.rs"));
    }
    candidates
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
        candidates.push(owner.join("src/main.rs"));
    }
    candidates
}
