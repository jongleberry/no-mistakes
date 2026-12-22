use super::manifest::{
    parse_local_package_bindings, parse_local_package_paths, parse_manifest_products,
    parse_manifest_targets,
};
use super::manifest_files::{
    discover_manifest_paths, resolve_package_manifest, SwiftToolchainVersion,
};
use super::xcode::{self, SwiftXcodeDiagnostic};
use super::SwiftPackageFacts;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeConfig;
use crate::invocation::check_timeout;
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct CollectedPackages {
    pub packages: Vec<SwiftPackageFacts>,
    pub unread_manifests: BTreeSet<PathBuf>,
    pub xcode_diagnostics: Vec<SwiftXcodeDiagnostic>,
}

pub(super) fn collect_all_packages(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    toolchain_version: Option<&str>,
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
) -> CollectedPackages {
    let parsed_version = toolchain_version.and_then(|v| SwiftToolchainVersion::parse(v).ok());
    let mut unread_manifests = BTreeSet::new();
    let mut package_facts: Vec<SwiftPackageFacts> = packages
        .iter()
        .take_while(|_| check_timeout().is_ok())
        .filter_map(|p| {
            parse_package(
                root,
                p,
                all_files,
                parsed_version,
                sources,
                &mut unread_manifests,
            )
        })
        .collect();
    let mut xcode_diagnostics = Vec::new();
    if !xcode.is_empty() {
        let xcode_result = xcode::collect_xcode_packages(root, all_files, xcode, sources);
        xcode_diagnostics = xcode_result.diagnostics;
        let known_roots: BTreeSet<PathBuf> = package_facts
            .iter()
            .map(|pkg| pkg.package_root.clone())
            .collect();
        for extra_root in xcode_result.extra_swift_packages {
            if !known_roots.contains(&extra_root) {
                if let Some(pkg) = parse_package_at_root(
                    extra_root,
                    all_files,
                    parsed_version,
                    sources,
                    &mut unread_manifests,
                ) {
                    package_facts.push(pkg);
                }
            }
        }
        package_facts.extend(xcode_result.packages);
    }
    CollectedPackages {
        packages: package_facts,
        unread_manifests,
        xcode_diagnostics,
    }
}

fn parse_package(
    root: &Path,
    package: &str,
    all_files: &[PathBuf],
    toolchain_version: Option<SwiftToolchainVersion>,
    sources: Option<&SourceStore>,
    unread_files: &mut BTreeSet<PathBuf>,
) -> Option<SwiftPackageFacts> {
    let package_root = RepoPath::resolve_os_path(root, package.trim_end_matches(['/', '\\']));
    parse_package_at_root(
        package_root,
        all_files,
        toolchain_version,
        sources,
        unread_files,
    )
}

fn parse_package_at_root(
    package_root: PathBuf,
    all_files: &[PathBuf],
    toolchain_version: Option<SwiftToolchainVersion>,
    sources: Option<&SourceStore>,
    unread_files: &mut BTreeSet<PathBuf>,
) -> Option<SwiftPackageFacts> {
    let manifest_paths = discover_manifest_paths(&package_root, all_files);
    let manifest =
        resolve_package_manifest(&package_root, &manifest_paths, toolchain_version, sources)?;
    let Some(source) = SourceStore::read_optional(sources, &manifest) else {
        if manifest_paths.contains(&manifest) {
            unread_files.insert(manifest);
        }
        return None;
    };
    let norm = crate::codebase::ts_resolver::normalize_path;
    let targets = parse_manifest_targets(&source)
        .into_iter()
        .map(|mut t| {
            t.roots
                .iter_mut()
                .for_each(|r| *r = package_root.join(norm(r.as_path())));
            (t.name.clone(), t)
        })
        .collect();
    Some(SwiftPackageFacts {
        package_root,
        manifest_paths,
        local_package_paths: parse_local_package_paths(&source),
        local_package_bindings: parse_local_package_bindings(&source),
        products: parse_manifest_products(&source),
        targets,
        xcode: None,
    })
}
