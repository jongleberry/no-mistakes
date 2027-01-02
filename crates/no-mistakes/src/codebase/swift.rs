pub mod exports;
#[doc(hidden)]
pub mod imports;
pub(crate) mod manifest;
mod manifest_files;
mod package_loader;
mod resolved;
#[doc(hidden)]
pub mod scanner;
mod source;
mod target_membership;
pub(crate) mod types;
#[doc(hidden)]
pub mod xcode;
pub(crate) use manifest_files::visible_package_manifests;
#[doc(hidden)]
pub use manifest_files::{
    is_swift_manifest_file, is_swift_manifest_name, is_versioned_swift_manifest,
    select_primary_manifest, select_primary_manifest_on_disk, SwiftToolchainVersion,
};
use target_membership::{collect_swift_source_files, index_parsed_swift_files, target_index};
pub use types::{SwiftFactMap, SwiftFileFacts, SwiftPackageFacts};
pub(crate) use types::{SwiftResource, SwiftResourcePath, SwiftTargetFacts, SwiftTestMethod};
#[doc(hidden)]
pub use xcode::is_xcode_manifest_path;

use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeConfig;
use crate::invocation::check_timeout;
use package_loader::collect_all_packages;
pub(crate) use package_loader::swiftpm_test_membership;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub use manifest::{
    dependency_only_manifest_change, formatting_only_manifest_change, SwiftManifestDiagnostic,
};
#[doc(hidden)]
pub use resolved::{diff_resolved_pins, parse_resolved_pins, SwiftResolvedDiagnostic};
#[doc(hidden)]
pub use source::http::{extract_routes_from_tree, labeled_args, trailing_closure};
pub(crate) use source::{file_reads::SwiftPathHelper, invocations::resolve_swift_invocations};
use source::{parse_swift_file_with_sources, SwiftDemand};

pub fn collect_swift_facts_with_toolchain(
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

pub fn collect_swift_facts_with_config(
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
        SwiftDemand::analysis(include_invocations),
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
        SwiftDemand::PLAN,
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
    demand: SwiftDemand,
    project: impl FnOnce(&mut [SwiftPackageFacts], &[PathBuf], &mut SwiftOwners),
) -> SwiftFactMap {
    #[cfg(any(test, feature = "test-support", feature = "test-instrumentation"))]
    test_support::record_fact_collection(root);
    if packages.is_empty() && xcode.is_empty() {
        return SwiftFactMap {
            invocations_collected: demand.invocations,
            ..Default::default()
        };
    }
    let package_loader::CollectedPackages {
        packages: mut package_facts,
        unread_manifests,
        missing_package_roots,
        xcode_diagnostics,
    } = collect_all_packages(root, all_files, packages, toolchain_version, xcode, sources);
    if package_facts.is_empty() {
        return SwiftFactMap {
            unread_files: unread_manifests,
            missing_package_roots,
            invocations_collected: demand.invocations,
            xcode_diagnostics,
            ..Default::default()
        };
    }
    let swift_files = collect_swift_source_files(all_files, &package_facts);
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
                demand,
            );
            Some((path.clone(), file))
        })
        .while_some()
        .collect();
    parsed.sort_by(|a, b| a.0.cmp(&b.0));

    let mut facts = SwiftFactMap {
        packages: package_facts,
        unread_files: unread_manifests,
        missing_package_roots,
        invocations_collected: demand.invocations,
        xcode_diagnostics,
        ..Default::default()
    };
    index_parsed_swift_files(&mut facts, parsed);
    source::retain_shadowed_tests(&mut facts);
    xcode::validate_target_filters(&mut facts);
    facts
}

#[cfg(any(test, feature = "test-support", feature = "test-instrumentation"))]
pub mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
