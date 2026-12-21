mod manifest;
mod manifest_files;
mod resolved;
pub(crate) mod scanner;
mod source;
mod target_membership;
mod types;
mod xcode;
pub(crate) use manifest_files::{
    is_swift_manifest_file, is_swift_manifest_name, visible_package_manifests,
};
use target_membership::target_index;
pub(crate) use types::{SwiftFactMap, SwiftFileFacts, SwiftPackageFacts, SwiftTargetFacts};
pub(crate) use xcode::is_xcode_manifest_path;

use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeConfig;
use crate::invocation::check_timeout;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(crate) use manifest::{
    dependency_only_manifest_change, formatting_only_manifest_change, SwiftManifestDiagnostic,
};
use manifest_files::{parse_package, parse_package_at_root};
pub(crate) use resolved::{diff_resolved_pins, parse_resolved_pins, SwiftResolvedDiagnostic};
use source::parse_swift_file_with_sources;

#[cfg(test)]
pub(crate) fn collect_swift_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
) -> SwiftFactMap {
    collect_swift_facts_with_sources(root, all_files, packages, None)
}

pub(crate) fn collect_swift_facts_with_sources(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: Option<&SourceStore>,
) -> SwiftFactMap {
    collect_swift_facts_with_xcode(root, all_files, packages, &XcodeConfig::default(), sources)
}

pub(crate) fn collect_swift_facts_with_xcode(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
) -> SwiftFactMap {
    collect_projected_swift_facts_with_xcode(
        root,
        all_files,
        packages,
        xcode,
        sources,
        |_, _, _| {},
    )
}

pub(crate) type SwiftOwners = HashMap<PathBuf, (String, bool)>;

pub(crate) fn collect_projected_swift_facts_with_xcode(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    xcode: &XcodeConfig,
    sources: Option<&SourceStore>,
    project: impl FnOnce(&mut [SwiftPackageFacts], &[PathBuf], &mut SwiftOwners),
) -> SwiftFactMap {
    #[cfg(any(test, feature = "test-instrumentation"))]
    test_support::record_fact_collection(root);
    if packages.is_empty() && xcode.is_empty() {
        return SwiftFactMap::default();
    }
    let mut package_facts: Vec<SwiftPackageFacts> = packages
        .iter()
        .take_while(|_| check_timeout().is_ok())
        .filter_map(|package| parse_package(root, package, all_files, sources))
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
                if let Some(pkg) = parse_package_at_root(extra_root, all_files, sources) {
                    package_facts.push(pkg);
                }
            }
        }
        package_facts.extend(xcode_result.packages);
    }
    if package_facts.is_empty() {
        return SwiftFactMap {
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
                    || package_facts
                        .iter()
                        .any(|pkg| path.starts_with(&pkg.package_root)))
        })
        .cloned()
        .collect();

    let mut target_by_file = target_index(&mut package_facts, &swift_files);
    project(&mut package_facts, &swift_files, &mut target_by_file);
    let mut parsed: Vec<(PathBuf, Option<SwiftFileFacts>)> = swift_files
        .par_iter()
        .map(|path| {
            check_timeout().ok()?;
            let file =
                parse_swift_file_with_sources(path, target_by_file.get(path).cloned(), sources);
            Some((path.clone(), file))
        })
        .while_some()
        .collect();
    parsed.sort_by(|a, b| a.0.cmp(&b.0));

    let mut facts = SwiftFactMap {
        packages: package_facts,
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
    source::retain_shadowed_tests(&mut facts);
    facts
}

#[cfg(any(test, feature = "test-instrumentation"))]
pub mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
