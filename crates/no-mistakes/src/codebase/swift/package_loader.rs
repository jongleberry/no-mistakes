use super::manifest::{
    expand_manifest, has_unread_products, parse_local_package_bindings, parse_local_package_paths,
    parse_manifest_products, parse_manifest_targets, targets_by_name,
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
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) struct CollectedPackages {
    pub packages: Vec<SwiftPackageFacts>,
    pub unread_manifests: BTreeSet<PathBuf>,
    pub missing_package_roots: BTreeSet<PathBuf>,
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
    let mut missing_package_roots = BTreeSet::new();
    let mut package_facts: Vec<SwiftPackageFacts> = packages
        .iter()
        .take_while(|_| check_timeout().is_ok())
        .filter_map(|p| {
            parse_package_at_root(
                RepoPath::resolve_os_path(root, p.trim_end_matches(['/', '\\'])),
                all_files,
                parsed_version,
                sources,
                &mut unread_manifests,
                Some(&mut missing_package_roots),
            )
        })
        .collect();
    let mut xcode_diagnostics = Vec::new();
    if !xcode.is_empty() {
        let xcode_result = xcode::collect_xcode_packages(root, all_files, xcode, sources);
        xcode_diagnostics = xcode_result.diagnostics;
        // Xcode also loads the local packages that a local package depends on.
        let mut pending = VecDeque::from(xcode_result.extra_swift_packages);
        let mut seen = BTreeSet::new();
        while let Some(package_root) = pending.pop_front() {
            if check_timeout().is_err() || !seen.insert(package_root.clone()) {
                continue;
            }
            if let Some(known) = package_facts
                .iter()
                .find(|pkg| pkg.package_root == package_root)
            {
                pending.extend(known.local_package_roots());
            } else if let Some(pkg) = parse_package_at_root(
                package_root,
                all_files,
                parsed_version,
                sources,
                &mut unread_manifests,
                None,
            ) {
                pending.extend(pkg.local_package_roots());
                package_facts.push(pkg);
            }
        }
        package_facts.extend(xcode_result.packages);
        xcode_diagnostics.extend(xcode::workspace_packages::link_workspace_packages(
            &mut package_facts,
            &xcode_result.workspaces,
        ));
        xcode_diagnostics.sort();
        xcode_diagnostics.dedup();
    }
    CollectedPackages {
        packages: package_facts,
        unread_manifests,
        missing_package_roots,
        xcode_diagnostics,
    }
}

fn parse_package_at_root(
    package_root: PathBuf,
    all_files: &[PathBuf],
    toolchain_version: Option<SwiftToolchainVersion>,
    sources: Option<&SourceStore>,
    unread_files: &mut BTreeSet<PathBuf>,
    missing_roots: Option<&mut BTreeSet<PathBuf>>,
) -> Option<SwiftPackageFacts> {
    let manifest_paths = discover_manifest_paths(&package_root, all_files);
    let Some(manifest) =
        resolve_package_manifest(&package_root, &manifest_paths, toolchain_version, sources)
    else {
        missing_roots?.insert(package_root);
        return None;
    };
    // ast-grep-ignore: no-discarded-source-read
    let Ok(source) = SourceStore::read_prepared_or_open(sources, &manifest) else {
        if manifest_paths.contains(&manifest) {
            unread_files.insert(manifest);
        } else if let Some(missing) = missing_roots {
            missing.insert(package_root);
        }
        return None;
    };
    let expanded = expand_manifest(&source);
    let (source, tree, gaps, has_parse_error) = (
        expanded.text,
        expanded.tree,
        expanded.gaps,
        expanded.has_parse_error,
    );
    let gaps = gaps
        .into_iter()
        .map(|gap| (manifest.clone(), gap))
        .collect();
    let norm = crate::codebase::ts_resolver::normalize_path;
    let targets = parse_manifest_targets(&tree, &source)
        .into_iter()
        .map(|mut t| {
            t.roots
                .iter_mut()
                .for_each(|r| *r = package_root.join(norm(r.as_path())));
            t
        });
    let has_files = |root: &Path| all_files.iter().any(|file| file.starts_with(root));
    let targets = targets_by_name(targets, has_files);
    let mut products = parse_manifest_products(&tree, &source);
    products.guess_targets(|name| targets.contains_key(name));
    Some(SwiftPackageFacts {
        package_root,
        manifest_paths,
        local_package_paths: parse_local_package_paths(&source),
        local_package_bindings: parse_local_package_bindings(&source),
        has_unread_products: has_unread_products(&tree, &source, &products),
        products: products.targets,
        partial_products: products.partial,
        manifest_gaps: gaps,
        has_parse_error,
        targets,
        xcode: None,
    })
}

/// SwiftPM defines test membership in the manifest and the source inventory.
/// Stop after assigning target members when no per-file facts are requested.
pub(crate) fn swiftpm_test_membership(
    root: &Path,
    all_files: &[PathBuf],
    swift: &crate::config::v2::schema::SwiftConfig,
) -> super::SwiftFactMap {
    let mut packages = collect_all_packages(
        root,
        all_files,
        &swift.packages,
        swift.toolchain_version.as_deref(),
        &swift.xcode,
        None,
    )
    .packages;
    let files = super::collect_swift_source_files(all_files, &packages);
    super::target_index(&mut packages, &files);
    super::SwiftFactMap {
        packages,
        ..Default::default()
    }
}
