use no_mistakes_core::codebase::swift::{
    is_swift_manifest_file, is_versioned_swift_manifest, select_primary_manifest,
    SwiftToolchainVersion,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod initializer;
mod manifest;
mod platforms;
mod targets;
use platforms::{parse_platforms, Platforms};
use targets::{parse_targets, ParsedTarget};

pub(crate) enum FileScope {
    Skip,
    PortableTest,
    Uncertain(&'static str),
}

pub(crate) struct PackageIndex {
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
    pub(super) fn from_files(
        all_files: &[PathBuf],
        sources: &SourceStore,
        toolchain_version: Option<&str>,
    ) -> Self {
        let parsed_version = toolchain_version.and_then(|v| SwiftToolchainVersion::parse(v).ok());
        let mut by_root: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        for path in all_files.iter().filter(|path| is_swift_manifest_file(path)) {
            if let Some(root) = path.parent() {
                by_root
                    .entry(root.to_path_buf())
                    .or_default()
                    .push(path.clone());
            }
        }
        Self::from_resolved(by_root.into_iter().map(|(root, manifests)| {
            let resolved = resolve_manifest_source(&root, &manifests, parsed_version, sources);
            (root, resolved)
        }))
    }

    pub(crate) fn from_resolved(
        manifests: impl IntoIterator<Item = (PathBuf, Result<Arc<str>, &'static str>)>,
    ) -> Self {
        let mut packages: Vec<_> = manifests
            .into_iter()
            .map(|(root, source)| {
                let state = match source {
                    Ok(source) => parse_manifest(&root, &source),
                    Err(reason) => PackageState::Uncertain(reason),
                };
                PackageInfo { root, state }
            })
            .collect();
        sort_packages(&mut packages);
        Self { packages }
    }

    pub(crate) fn classify(&self, path: &Path) -> FileScope {
        if is_swift_manifest_file(path) {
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

fn sort_packages(packages: &mut [PackageInfo]) {
    packages.sort_by(|a, b| {
        b.root
            .components()
            .count()
            .cmp(&a.root.components().count())
            .then_with(|| a.root.cmp(&b.root))
    });
}

fn resolve_manifest_source(
    root: &Path,
    manifests: &[PathBuf],
    toolchain_version: Option<SwiftToolchainVersion>,
    sources: &SourceStore,
) -> Result<Arc<str>, &'static str> {
    if toolchain_version.is_none() && manifests.iter().any(|p| is_versioned_swift_manifest(p)) {
        return Err("cannot statically determine targets with a version-specific Package manifest");
    }
    let Some(selected) = select_primary_manifest(root, manifests, toolchain_version) else {
        return Err("no Package manifest matches configured tests.swift.toolchainVersion");
    };
    sources
        .read_source_path(&selected)
        .map_err(|_| "cannot read Package.swift for this Swift file")
}

fn parse_manifest(package_root: &Path, source: &str) -> PackageState {
    if manifest::has_conditional_directive(source) {
        return PackageState::Uncertain(
            "cannot statically determine targets or platforms in a conditional Package.swift",
        );
    }
    let Some(initializer) = initializer::parse(source) else {
        return PackageState::Uncertain("cannot statically parse Package.swift");
    };
    let (open, close) = initializer.argument_bounds;
    let body = &source[open + 1..close];
    let platforms = if manifest::mutates_field_outside(source, open, close, "platforms") {
        Platforms::Uncertain
    } else {
        parse_platforms(body)
    };
    if initializer.targets_may_change {
        return PackageState::Uncertain(
            "cannot statically determine targets used outside the Package initializer",
        );
    }
    let (targets, targets_uncertain) =
        parse_targets(package_root, body, initializer.supports_single_target_root);
    PackageState::Parsed {
        platforms,
        targets,
        targets_uncertain,
    }
}
