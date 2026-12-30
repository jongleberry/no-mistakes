// Traces lockfile package changes into test candidates for configured framework plans.
// This mirrors plan.rs §4b (non-framework path) but produces SelectedTest items
// that the caller can merge into the dependencies group.
use super::super::configured_plan_candidates::{
    bfs_path_find_set, bfs_path_find_set_from, bfs_path_find_set_prefixed, merge_selected,
};
use super::super::plan::{impact_reason_label, path_confidence, relative_path, slash_node_name};
use super::super::{
    via_details_from_edges, ImpactReason, SelectedTest, TestPlan, TestPlanGroupResult,
};
use super::fallback::{fallback_plan, FallbackRequest};
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::codebase::workspaces::WorkspaceMap;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

pub(super) struct LockfileSeedResult {
    pub(super) candidates: Vec<SelectedTest>,
    /// Changed dependencies with no path to a test, including tooling like
    /// `typescript`, or with matching files in `unreached_files` even when
    /// other matching files reach tests.
    pub(super) untraceable_dependencies: Vec<UntraceableLockfileDependency>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct UntraceableLockfileDependency {
    pub(super) package_name: String,
    pub(super) lockfile: String,
    pub(super) unreached_files: Vec<String>,
}

pub(crate) fn first_untraceable_lockfile_dependency(
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    discovered: &DiscoveredTests,
    framework: Option<crate::tests::TestFramework>,
) -> Option<String> {
    if prepared.lockfile_changed_packages.is_empty() {
        return None;
    }
    let Ok(graph) = prepared.graph() else {
        return Some("Failed to build dependency graph for lockfile check".to_string());
    };
    let all_test_set: HashSet<PathBuf> = discovered.tests.iter().cloned().collect();
    let packages = framework.map(|runner| prepared.framework_packages(runner));
    let result = lockfile_seed_candidates(
        packages
            .as_deref()
            .unwrap_or(&prepared.lockfile_changed_packages),
        &prepared.workspace_map,
        graph,
        prepared,
        &all_test_set,
        framework
            .is_none_or(|f| f == crate::tests::TestFramework::Playwright)
            .then_some(discovered),
        usize::MAX,
    );
    result
        .untraceable_dependencies
        .into_iter()
        .find(|dep| crate::tests::lockfile_changes::native_framework(&dep.lockfile).is_none())
        .map(|dep| {
            format!(
                "`{}` changed a dependency without a causal path to a configured test; full-suite selection requires global fallback opt-in",
                dep.lockfile
            )
        })
}

pub(super) fn lockfile_seed_candidates(
    lockfile_changed_packages: &[crate::tests::prepared_plan::LockfileChangedPackage],
    workspace_map: &WorkspaceMap,
    graph: &DepGraph,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    all_test_set: &HashSet<PathBuf>,
    playwright: Option<&DiscoveredTests>,
    reason_limit: usize,
) -> LockfileSeedResult {
    let root = &prepared.root;
    let mut candidates_map: std::collections::BTreeMap<String, SelectedTest> =
        std::collections::BTreeMap::new();
    let mut untraceable_dependencies = std::collections::BTreeSet::new();
    let subpaths = package_scope::PackageSubpaths::of(graph, prepared, lockfile_changed_packages);

    let starts: Vec<_> = lockfile_changed_packages
        .iter()
        .map(|change| subpaths.start_nodes(graph, change, workspace_map, true))
        .collect();
    let mut reasons = crate::tests::plan_types::PackageReasons::with_limit(reason_limit);
    let mut walks = walks::Walks::new(&starts);
    for (change, start_nodes) in lockfile_changed_packages.iter().zip(&starts) {
        let pkg_name = &change.package_name;
        let lockfile_rel = &change.lockfile_rel;
        let mut seeded_any_test = false;
        let mut reached_tests = HashSet::new();
        for start_node in start_nodes {
            let hits = walks.trace(start_node, || {
                trace_start(
                    &mut reasons,
                    root,
                    graph,
                    all_test_set,
                    playwright,
                    start_node,
                    lockfile_rel,
                )
            });
            seeded_any_test |= !hits.is_empty();
            for (file, mut hit) in hits {
                reached_tests.insert(no_mistakes::codebase::ts_resolver::normalize_path(
                    &crate::config::resolve(root, Path::new(&file)),
                ));
                if reasons.count_only(&file) {
                    candidates_map
                        .entry(file)
                        .or_insert_with(|| SelectedTest::without_reasons(hit.test_file));
                    continue;
                }
                hit.retarget(lockfile_rel);
                candidates_map
                    .entry(file)
                    .and_modify(|prior| merge::append_seed(prior, &mut hit))
                    .or_insert(hit);
            }
        }
        if !seeded_any_test && change.warn_if_untraceable {
            untraceable_dependencies.insert(UntraceableLockfileDependency {
                package_name: pkg_name.clone(),
                lockfile: lockfile_rel.clone(),
                unreached_files: Vec::new(),
            });
        } else if seeded_any_test && change.warn_if_untraceable {
            if let Some(native_nodes) = subpaths.native.nodes(change) {
                let unreached_files = native_unreached::unreached_native_importers(
                    root,
                    graph,
                    native_nodes,
                    reached_tests,
                    |path| all_test_set.contains(path),
                );
                if !unreached_files.is_empty() {
                    untraceable_dependencies.insert(UntraceableLockfileDependency {
                        package_name: pkg_name.clone(),
                        lockfile: lockfile_rel.clone(),
                        unreached_files,
                    });
                }
            }
        }
    }

    LockfileSeedResult {
        candidates: candidates_map
            .into_values()
            .map(SelectedTest::unique_reasons)
            .collect(),
        untraceable_dependencies: untraceable_dependencies.into_iter().collect(),
    }
}

mod insert;
pub(in crate::tests) mod walks;
use insert::trace_start;

#[path = "lockfile_seeds/dotnet.rs"]
mod dotnet;
pub(super) use dotnet::dotnet_dependency_seed_candidates;

#[path = "lockfile_seeds/swift.rs"]
mod swift;
pub(super) use swift::{swift_manifest_seed_candidates, swift_resolved_seed_candidates};

#[path = "lockfile_seeds/merge.rs"]
mod merge;
pub(super) use merge::merge_lockfile_seed_candidates;

#[path = "lockfile_seeds/apply.rs"]
mod apply;
pub(super) use apply::{apply_lockfile_seeds, LockfileSeedApplication, LockfileSeedSelection};

#[path = "lockfile_seeds/native_unreached.rs"]
pub(in crate::tests) mod native_unreached;

#[path = "lockfile_seeds/package_scope.rs"]
pub(in crate::tests) mod package_scope;
