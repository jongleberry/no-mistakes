pub(crate) mod exports;
pub(crate) mod imports;
mod manifest;
mod manifest_files;
mod package_loader;
mod resolved;
pub(crate) mod scanner;
mod source;
mod target_membership;
mod types;
mod xcode;
pub(crate) use manifest_files::{
    is_swift_manifest_file, is_swift_manifest_name, is_versioned_swift_manifest,
    select_primary_manifest, select_primary_manifest_on_disk, visible_package_manifests,
    SwiftToolchainVersion,
};
use target_membership::target_index;
pub(crate) use types::{SwiftFactMap, SwiftFileFacts, SwiftPackageFacts, SwiftTargetFacts};
pub(crate) use xcode::is_xcode_manifest_path;

use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeConfig;
use crate::invocation::check_timeout;
use package_loader::collect_all_packages;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(crate) use manifest::{
    dependency_only_manifest_change, formatting_only_manifest_change, SwiftManifestDiagnostic,
};
pub(crate) use resolved::{diff_resolved_pins, parse_resolved_pins, SwiftResolvedDiagnostic};
pub(crate) use source::http::extract_routes_from_tree;
pub(crate) use source::invocations::resolve_swift_invocations;
use source::parse_swift_file_with_sources;

pub(crate) fn collect_swift_facts_with_toolchain(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    toolchain_version: Option<&str>,
    sources: Option<&SourceStore>,
) -> SwiftFactMap {
    collect_swift_facts_with_options(
        root,
        all_files,
        packages,
        toolchain_version,
        &XcodeConfig::default(),
        sources,
        false,
    )
}

pub(crate) fn collect_swift_facts_with_config(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    toolchain_version: Option<&str>,
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
) -> SwiftFactMap {
    collect_swift_facts_with_options(
        root,
        all_files,
        packages,
        toolchain_version,
        xcode,
        sources,
        false,
    )
}

pub(crate) fn collect_swift_facts_with_options(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    toolchain_version: Option<&str>,
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
    include_invocations: bool,
) -> SwiftFactMap {
    collect_projected_swift_facts_inner(
        root,
        all_files,
        packages,
        toolchain_version,
        xcode,
        sources,
        include_invocations,
        |_, _, _| {},
    )
}

pub(crate) type SwiftOwners = HashMap<PathBuf, (String, bool)>;

pub(crate) fn collect_projected_swift_facts_with_config(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    toolchain_version: Option<&str>,
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
    project: impl FnOnce(&mut [SwiftPackageFacts], &[PathBuf], &mut SwiftOwners),
) -> SwiftFactMap {
    collect_projected_swift_facts_inner(
        root,
        all_files,
        packages,
        toolchain_version,
        xcode,
        sources,
        false,
        project,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "shared internal collector for SwiftPM, Xcode, projection, and invocation flags"
)]
fn collect_projected_swift_facts_inner(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    toolchain_version: Option<&str>,
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
    include_invocations: bool,
    project: impl FnOnce(&mut [SwiftPackageFacts], &[PathBuf], &mut SwiftOwners),
) -> SwiftFactMap {
    #[cfg(any(test, feature = "test-instrumentation"))]
    test_support::record_fact_collection(root);
    if packages.is_empty() && xcode.is_empty() {
        return SwiftFactMap {
            invocations_collected: include_invocations,
            ..Default::default()
        };
    }
    let package_loader::CollectedPackages {
        packages: mut package_facts,
        unread_manifests,
        xcode_diagnostics,
    } = collect_all_packages(root, all_files, packages, toolchain_version, xcode, sources);
    if package_facts.is_empty() {
        return SwiftFactMap {
            unread_files: unread_manifests,
            invocations_collected: include_invocations,
            xcode_diagnostics,
            ..Default::default()
        };
    }
    let explicit_members: BTreeSet<&PathBuf> = package_facts
        .iter()
        .flat_map(|pkg| pkg.targets.values())
        .flat_map(|t| t.members.iter())
        .collect();
    let swift_files: Vec<PathBuf> = all_files
        .iter()
        .take_while(|_| check_timeout().is_ok())
        .filter(|path| {
            path.extension().and_then(|ext| ext.to_str()) == Some("swift")
                && !is_swift_manifest_file(path)
                && (explicit_members.contains(path)
                    || package_facts.iter().any(|pkg| {
                        path.starts_with(&pkg.package_root)
                            || pkg
                                .targets
                                .values()
                                .any(|target| target.membership(path).is_some())
                    }))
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
        xcode_diagnostics,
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
    for package in &facts.packages {
        for target in package.targets.values() {
            for member in &target.members {
                if facts.files.contains_key(member) {
                    facts
                        .files_by_target
                        .entry(target.name.clone())
                        .or_default()
                        .insert(member.clone());
                }
            }
        }
    }
    source::retain_shadowed_tests(&mut facts);
    facts
}

#[cfg(any(test, feature = "test-instrumentation"))]
pub mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
