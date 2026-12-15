use super::{
    global_config_fallback, relative_path, warnings, Confidence, ImpactReason, PlanArgs,
    SelectedTest, TestPlan, Warning, WarningKey,
};
use crate::tests::configured_plan::lockfile_seeds::package_scope::scoped_importer_start_nodes;
use crate::tests::configured_plan::native_semantic_seeds::NativeSemanticSeedResult;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::{push_unique_warnings, untraceable_package_dependency_warning};
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes::codebase::test_filter::TestFileFilter;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
mod trace;
use trace::{trace_lockfile_seed, LockfileSeedContext, LockfileSeedState};
pub(super) struct DependencySeedContext<'a> {
    pub(super) args: &'a PlanArgs,
    pub(super) prepared: &'a PreparedTestPlanRequest,
    pub(super) graph: &'a DepGraph,
    pub(super) test_filter: &'a TestFileFilter,
    pub(super) all_test_files: &'a [PathBuf],
    pub(super) native_semantic_seeds: &'a NativeSemanticSeedResult,
}

pub(super) struct DependencySeedState<'a> {
    pub(super) selected_map: &'a mut HashMap<PathBuf, SelectedTest>,
    pub(super) warnings: &'a mut Vec<Warning>,
    pub(super) warnings_seen: &'a mut HashSet<WarningKey>,
}

pub(super) fn trace_and_fallback(
    context: DependencySeedContext<'_>,
    state: DependencySeedState<'_>,
) -> Option<TestPlan> {
    let DependencySeedContext {
        args,
        prepared,
        graph,
        test_filter,
        all_test_files,
        native_semantic_seeds,
    } = context;
    let DependencySeedState {
        selected_map,
        warnings,
        warnings_seen,
    } = state;
    let root = &prepared.root;
    let workspace_map = &prepared.workspace_map;
    let mut untraceable_dependencies = BTreeSet::new();
    for change in &prepared.lockfile_changed_packages {
        let pkg_name = &change.package_name;
        let lockfile_rel = &change.lockfile_rel;
        let manifest_scope = &change.manifest_scope;
        let Some(start_node) = lockfile_start_node(
            graph,
            workspace_map.resolve_package(pkg_name),
            pkg_name,
            lockfile_rel,
            change.warn_if_untraceable,
            &mut untraceable_dependencies,
        ) else {
            continue;
        };
        let start_nodes =
            scoped_importer_start_nodes(graph, &start_node, manifest_scope, workspace_map);
        let mut seeded_any_test = false;
        for scoped_start in start_nodes {
            trace_lockfile_seed(
                LockfileSeedContext {
                    graph,
                    test_filter,
                    root,
                    lockfile_rel,
                },
                LockfileSeedState {
                    selected_map,
                    seeded_any_test: &mut seeded_any_test,
                },
                &scoped_start,
            );
        }
        if !seeded_any_test {
            record_untraceable(
                change.warn_if_untraceable,
                lockfile_rel,
                pkg_name,
                &mut untraceable_dependencies,
            );
        }
    }

    push_unique_warnings(
        warnings,
        untraceable_dependencies
            .iter()
            .map(|(file, package_name)| untraceable_package_dependency_warning(file, package_name)),
    );
    if global_config_fallback(args) {
        if let Some((file, _)) = untraceable_dependencies.iter().next() {
            warnings::extend_analysis_warnings(prepared, warnings, warnings_seen);
            return Some(fallback_plan(
                all_test_files,
                root,
                warnings,
                file,
                "transitive dependency",
                format!(
                    "`{file}` changed a transitive dependency; falling back to full test suite"
                ),
            ));
        }
    }

    native_semantic_seeds.extend_warnings(warnings, warnings_seen);
    if global_config_fallback(args) {
        if let Some(file) = native_semantic_seeds.first_untraceable() {
            warnings::extend_analysis_warnings(prepared, warnings, warnings_seen);
            return Some(fallback_plan(
                all_test_files,
                root,
                warnings,
                file,
                "native dependency",
                format!(
                    "`{file}` changed a native dependency without a causal test path; falling back to full test suite"
                ),
            ));
        }
    }
    None
}

fn lockfile_start_node(
    graph: &DepGraph,
    workspace_entry: Option<&PathBuf>,
    package_name: &str,
    lockfile_rel: &str,
    warn_if_untraceable: bool,
    untraceable: &mut BTreeSet<(String, String)>,
) -> Option<NodeId> {
    let module_node = NodeId::module(package_name.to_string());
    if graph.has_reverse_node(&module_node) {
        return Some(module_node);
    }
    if let Some(entry) = workspace_entry {
        return Some(NodeId::file(entry.clone()));
    }
    record_untraceable(warn_if_untraceable, lockfile_rel, package_name, untraceable);
    None
}

fn record_untraceable(
    warn: bool,
    lockfile_rel: &str,
    package_name: &str,
    untraceable: &mut BTreeSet<(String, String)>,
) {
    if warn {
        untraceable.insert((lockfile_rel.to_string(), package_name.to_string()));
    }
}

fn fallback_plan(
    all_test_files: &[PathBuf],
    root: &std::path::Path,
    warnings: &[Warning],
    file: &str,
    via: &str,
    fallback_reason: String,
) -> TestPlan {
    let mut selected_tests: Vec<SelectedTest> = all_test_files
        .iter()
        .map(|test| {
            let test_file = relative_path(root, test);
            SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: test_file.clone(),
                confidence: Confidence::High,
                targets: Vec::new(),
                reasons: vec![ImpactReason {
                    changed_file: file.to_string(),
                    path: vec![file.to_string(), test_file],
                    via: vec![via.to_string()],
                    via_details: Vec::new(),
                }],
            }
        })
        .collect();
    selected_tests.sort_by(|left, right| left.test_file.cmp(&right.test_file));
    TestPlan {
        changed_files: Vec::new(),
        selected_tests,
        groups: Vec::new(),
        warnings: warnings.to_vec(),
        fallback_triggered: true,
        fallback_reason: Some(fallback_reason),
        ..Default::default()
    }
}
