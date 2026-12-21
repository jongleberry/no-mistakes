pub(crate) mod imports;
mod manifest;
mod manifest_files;
mod resolved;
pub(crate) mod scanner;
mod source;
mod target_membership;
mod types;
pub(crate) use manifest_files::{
    is_swift_manifest_file, is_swift_manifest_name, is_versioned_swift_manifest,
    select_primary_manifest, select_primary_manifest_on_disk, visible_package_manifests,
    SwiftToolchainVersion,
};
use target_membership::target_index;
pub(crate) use types::{SwiftFactMap, SwiftFileFacts, SwiftPackageFacts, SwiftTargetFacts};

use crate::codebase::ts_source::SourceStore;
use crate::invocation::check_timeout;
use no_mistakes_invocation::RepoPath;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(crate) use manifest::{
    dependency_only_manifest_change, formatting_only_manifest_change, SwiftManifestDiagnostic,
};
use manifest::{
    parse_local_package_bindings, parse_local_package_paths, parse_manifest_products,
    parse_manifest_targets,
};
pub(crate) use resolved::{diff_resolved_pins, parse_resolved_pins, SwiftResolvedDiagnostic};
pub(crate) use source::http::extract_routes_from_tree;
pub(crate) use source::invocations::resolve_swift_invocations;
use source::parse_swift_file_with_sources;

pub(crate) fn collect_swift_facts_with_toolchain(
    root: &Path, all_files: &[PathBuf], packages: &[String], toolchain_version: Option<&str>, sources: Option<&SourceStore>,
) -> SwiftFactMap {
    collect_swift_facts_with_options(root, all_files, packages, toolchain_version, sources, false)
}

pub(crate) fn collect_swift_facts_with_options(
    root: &Path, all_files: &[PathBuf], packages: &[String], toolchain_version: Option<&str>, sources: Option<&SourceStore>, include_invocations: bool,
) -> SwiftFactMap {
    collect_projected_swift_facts_inner(root, all_files, packages, toolchain_version, sources, include_invocations, |_, _, _| {})
}

pub(crate) type SwiftOwners = HashMap<PathBuf, (String, bool)>;

pub(crate) fn collect_projected_swift_facts_with_toolchain(
    root: &Path, all_files: &[PathBuf], packages: &[String], toolchain_version: Option<&str>, sources: Option<&SourceStore>,
    project: impl FnOnce(&mut [SwiftPackageFacts], &[PathBuf], &mut SwiftOwners),
) -> SwiftFactMap {
    collect_projected_swift_facts_inner(root, all_files, packages, toolchain_version, sources, false, project)
}

fn collect_projected_swift_facts_inner(
    root: &Path, all_files: &[PathBuf], packages: &[String], toolchain_version: Option<&str>, sources: Option<&SourceStore>,
    include_invocations: bool, project: impl FnOnce(&mut [SwiftPackageFacts], &[PathBuf], &mut SwiftOwners),
) -> SwiftFactMap {
    #[cfg(any(test, feature = "test-instrumentation"))]
    test_support::record_fact_collection(root);
    if packages.is_empty() {
        return SwiftFactMap { invocations_collected: include_invocations, ..Default::default() };
    }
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
    if package_facts.is_empty() {
        return SwiftFactMap {
            unread_files: unread_manifests,
            ..Default::default()
        };
    }
    let swift_files: Vec<PathBuf> = all_files
        .iter()
        .take_while(|_| check_timeout().is_ok())
        .filter(|path| {
            path.extension().and_then(|ext| ext.to_str()) == Some("swift")
                && !is_swift_manifest_file(path)
                && package_facts
                    .iter()
                    .any(|pkg| path.starts_with(&pkg.package_root))
        })
        .cloned()
        .collect();

    let mut target_by_file = target_index(&mut package_facts, &swift_files);
    project(&mut package_facts, &swift_files, &mut target_by_file);
    let mut parsed: Vec<(PathBuf, Option<SwiftFileFacts>)> = swift_files
        .par_iter()
        .map(|path| {
            check_timeout().ok()?;
            let file = parse_swift_file_with_sources(
                path,
                target_by_file.get(path).cloned(),
                sources,
                include_invocations,
            );
            Some((path.clone(), file))
        })
        .while_some()
        .collect();
    parsed.sort_by(|a, b| a.0.cmp(&b.0));

    let mut facts = SwiftFactMap {
        packages: package_facts,
        unread_files: unread_manifests,
        invocations_collected: include_invocations,
        ..Default::default()
    };
    for (path, file) in parsed.into_iter().take_while(|_| check_timeout().is_ok()) {
        let Some(file) = file else {
            facts.unread_files.insert(path);
            continue;
        };
        if let Some(target) = &file.target {
            facts
                .files_by_target
                .entry(target.clone())
                .or_default()
                .insert(file.path.clone());
        }
        for declaration in &file.declarations {
            facts
                .declarations
                .entry(declaration.clone())
                .or_default()
                .insert(file.path.clone());
        }
        facts.files.insert(file.path.clone(), file);
    }
    source::retain_shadowed_tests(&mut facts);
    facts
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
    let manifest_paths = manifest_files::discover_manifest_paths(&package_root, all_files);
    let manifest = manifest_files::resolve_package_manifest(
        &package_root,
        &manifest_paths,
        toolchain_version,
        sources,
    )?;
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
    })
}

#[cfg(any(test, feature = "test-instrumentation"))]
pub mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
