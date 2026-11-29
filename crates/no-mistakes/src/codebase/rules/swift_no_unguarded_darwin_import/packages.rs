use crate::codebase::ts_source::SourceStore;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod initializer;
mod manifest;
mod platforms;
mod targets;
use platforms::{parse_platforms, Platforms};
use rustc_hash::FxHashSet;
use targets::{parse_targets, ParsedTarget};

pub(super) enum FileScope {
    Skip,
    PortableTest,
    Uncertain(&'static str),
}

pub(super) struct PackageIndex {
    packages: Vec<PackageInfo>,
}

struct PackageInfo {
    root: PathBuf,
    state: PackageState,
}

enum PackageState {
    Uncertain(&'static str),
    Parsed {
        platforms: Platforms,
        targets: Vec<ParsedTarget>,
        targets_uncertain: bool,
    },
}

impl PackageIndex {
    pub(super) fn from_files(all_files: &[PathBuf], sources: &SourceStore) -> Self {
        let manifests = all_files
            .iter()
            .filter(|path| path.file_name().and_then(|n| n.to_str()) == Some("Package.swift"))
            .filter_map(|manifest_path| {
                let root = manifest_path.parent()?.to_path_buf();
                Some((root, sources.read_source_path(manifest_path).ok()))
            });
        let mut directories = FxHashSet::default();
        for file in all_files {
            for parent in file.ancestors().skip(1) {
                if !directories.insert(parent) {
                    break;
                }
            }
        }
        let mut index = Self::from_manifests(manifests, &directories);
        let versioned: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| is_versioned_manifest(path))
            .filter_map(|path| path.parent().map(Path::to_path_buf))
            .collect();
        for package in &mut index.packages {
            if versioned.contains(&package.root) {
                package.state = PackageState::Uncertain(
                    "cannot statically determine targets with a version-specific Package manifest",
                );
            }
        }
        index
    }

    pub(super) fn from_manifests(
        manifests: impl IntoIterator<Item = (PathBuf, Option<Arc<str>>)>,
        directories: &FxHashSet<&Path>,
    ) -> Self {
        let mut packages: Vec<_> = manifests
            .into_iter()
            .map(|(root, source)| {
                let state = match source {
                    Some(source) => parse_manifest(&root, &source, directories),
                    None => {
                        PackageState::Uncertain("cannot read Package.swift for this Swift file")
                    }
                };
                PackageInfo { root, state }
            })
            .collect();
        packages.sort_by(|a, b| {
            b.root
                .components()
                .count()
                .cmp(&a.root.components().count())
                .then_with(|| a.root.cmp(&b.root))
        });
        Self { packages }
    }

    pub(super) fn classify(&self, path: &Path) -> FileScope {
        if path.file_name().and_then(|n| n.to_str()) == Some("Package.swift")
            || is_versioned_manifest(path)
        {
            return FileScope::Skip;
        }
        let Some(package) = self.packages.iter().find(|pkg| path.starts_with(&pkg.root)) else {
            return FileScope::Skip;
        };
        let (platforms, targets, targets_uncertain) = match &package.state {
            PackageState::Uncertain(reason) => return FileScope::Uncertain(reason),
            PackageState::Parsed {
                platforms,
                targets,
                targets_uncertain,
            } => (*platforms, targets, *targets_uncertain),
        };
        let matched = targets
            .iter()
            .filter(|target| target.contains(path))
            .max_by_key(|target| target.root.components().count());
        match matched {
            Some(target) if !target.is_test => FileScope::Skip,
            Some(_) if platforms == Platforms::Portable => FileScope::PortableTest,
            Some(_) => {
                FileScope::Uncertain("cannot statically determine platforms in Package.swift")
            }
            None if targets_uncertain => {
                FileScope::Uncertain("cannot statically determine targets in Package.swift")
            }
            None => FileScope::Skip,
        }
    }
}

fn is_versioned_manifest(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("Package@swift-") && n.ends_with(".swift"))
}

fn parse_manifest(
    package_root: &Path,
    source: &str,
    directories: &FxHashSet<&Path>,
) -> PackageState {
    if manifest::has_conditional_directive(source) {
        return PackageState::Uncertain(
            "cannot statically determine targets or platforms in a conditional Package.swift",
        );
    }
    let Some((open, close)) = initializer::find_package_call(source) else {
        return PackageState::Uncertain("cannot statically parse Package.swift");
    };
    let body = &source[open + 1..close];
    let platforms = if manifest::mutates_field_outside(source, open, close, "platforms") {
        Platforms::Uncertain
    } else {
        parse_platforms(body)
    };
    if manifest::mutates_field_outside(source, open, close, "targets") {
        return PackageState::Uncertain(
            "cannot statically determine mutated targets in Package.swift",
        );
    }
    let (targets, targets_uncertain) = parse_targets(package_root, body, source, directories);
    PackageState::Parsed {
        platforms,
        targets,
        targets_uncertain,
    }
}
