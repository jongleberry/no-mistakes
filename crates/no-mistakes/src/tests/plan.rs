use crate::tests::search_strength::StrongestFirst;
use crate::tests::{
    push_resource_diagnostics, via_details_from_edges, warning_key, Confidence, ImpactEdgeDetail,
    ImpactReason, PlanArgs, ResourceCallSite, SelectedTest, TestPlan, Warning, WarningKey,
};
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::{queue_job_label, DepGraph, EdgeKind, NodeId};
use no_mistakes::codebase::rules::path_filter::GlobMatcher;
use no_mistakes::codebase::test_filter::TestFileFilter;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
include!("plan_extra_inputs.rs");
mod changed_inventory;
pub mod changes;
#[path = "plan_vitest_setup.rs"]
mod plan_vitest_setup;
pub(super) mod symfony;
mod unaccounted;
pub(crate) use changed_inventory::{generate_plan_with_prepared, merge_selected_by_test_file};
mod deleted_imports;
mod dependency_seeds;
pub(super) use deleted_imports::{
    configured_deleted_imports, deleted_group_candidates, import_deletions,
};
pub(crate) mod dotnet_warnings;
mod fallback;
mod framework;
mod global_config;
mod launch_warnings;
mod run;
pub mod size;
pub(crate) mod swift_warnings;
pub(in crate::tests) mod threshold;
pub use threshold::FullSuiteThreshold;
pub(super) mod trace_changed;
pub(crate) mod unread_sources;
mod warnings;
pub(crate) use global_config::global_config_trigger;
pub(crate) use run::run;
include!("plan/generate.rs");
fn generate_plan_with_prepared_inner(
    args: &PlanArgs,
    prepared: &super::prepared_plan::PreparedTestPlanRequest,
    include_glob: &GlobMatcher,
    cargo_view: &mut Option<super::configured_plan::CargoPlanView>,
    timing: Option<&mut crate::impacted_checks::timing::TimingTracker>,
) -> Result<TestPlan> {
    let root = &prepared.root;
    let collected = &prepared.collected;
    if let Some(framework) = args.framework {
        return framework::generate_framework_plan(args, prepared, framework, cargo_view, timing);
    }
    let changed_files = prepared.planning_changed_files(None);
    let deleted_files = &collected.deleted;
    if let Some(plan) = crate::perf_trace::trace("tests_plan.fallback", || {
        fallback::global_fallback_plan(args, prepared, &changed_files)
    }) {
        threshold::discover_fallback(prepared, include_glob, &plan);
        return Ok(plan);
    }
    // 3. Build graph and test filter
    let (graph, json_assets) = prepared.graph_with_json_assets()?;
    let (test_filter, all_test_files, native_test_set) =
        crate::perf_trace::trace("tests_plan.discovery", || -> Result<_> {
            let test_filter = prepared.test_filter().clone();
            let all_test_files = global_config::discover_all_tests_from_prepared(prepared);
            let mut native_test_set = HashSet::new();
            for framework in [super::TestFramework::Swift, super::TestFramework::Dotnet] {
                native_test_set.extend(prepared.discover_tests(framework)?.tests);
            }
            Ok((test_filter, all_test_files, native_test_set))
        })?;
    let (mut selected_map, mut warnings, mut warnings_seen, native_semantic_seeds) =
        crate::perf_trace::trace("tests_plan.select", || {
            let mut seed_files = native_test_set.clone();
            seed_files.extend(all_test_files.iter().cloned());
            threshold::discover_union(prepared, include_glob, &seed_files);
            let native_semantic_seeds =
                crate::tests::configured_plan::native_semantic_seeds::native_semantic_seed_candidates(
                    root, prepared, graph, &seed_files, None,
                );
            let mut selected_map: HashMap<PathBuf, SelectedTest> = HashMap::new();
            let mut warnings = prepared.tsconfig_warnings(None);
            warnings.extend_from_slice(&json_assets.warnings);
            let mut warnings_seen: HashSet<WarningKey> = warnings.iter().map(warning_key).collect();

            trace_changed::trace_changed_files(
                trace_changed::TraceChangedContext {
                    limit: prepared.output.trace_limit(args),
                    args,
                    graph,
                    test_filter: &test_filter,
                    root,
                    changed_files: &prepared.selection_roots(graph, &changed_files),
                },
                trace_changed::TraceChangedState {
                    selected_map: &mut selected_map,
                    warnings: &mut warnings,
                    warnings_seen: &mut warnings_seen,
                },
            );

            for candidate in &native_semantic_seeds.candidates {
                merge_selected_by_test_file(root, &mut selected_map, candidate);
            }
            (selected_map, warnings, warnings_seen, native_semantic_seeds)
        });

    if let Some(fallback_plan) = crate::perf_trace::trace("tests_plan.fallback", || {
        dependency_seeds::trace_and_fallback(
            dependency_seeds::DependencySeedContext {
                args,
                prepared,
                graph,
                test_filter: &test_filter,
                all_test_files: &all_test_files,
                native_semantic_seeds: &native_semantic_seeds,
            },
            dependency_seeds::DependencySeedState {
                selected_map: &mut selected_map,
                warnings: &mut warnings,
                warnings_seen: &mut warnings_seen,
            },
        )
    }) {
        return Ok(fallback_plan);
    }

    crate::perf_trace::trace("tests_plan.select", || -> Result<()> {
        warnings::extend_analysis_warnings(prepared, &mut warnings, &mut warnings_seen);

        // Trace deleted files and affected setup consumers.
        trace_deleted_files(
            prepared,
            graph,
            &test_filter,
            root,
            &mut selected_map,
            &mut warnings,
            &mut warnings_seen,
        );
        for test in deleted_imports::generic(prepared, &all_test_files)? {
            merge_selected_by_test_file(root, &mut selected_map, &test);
        }

        trace_entrypoints(
            &args.entrypoints,
            &args.entrypoint_symbols,
            graph,
            &test_filter,
            root,
            &mut selected_map,
            args.include_symbols,
        )?;
        let output = (&mut selected_map, &mut warnings, Some(include_glob));
        super::storage_dependents::for_plan(prepared, args, &changed_files, output)
    })?;

    let vitest_fallback_reason = crate::perf_trace::trace("tests_plan.fallback", || {
        plan_vitest_setup::apply_union_fallback(
            prepared,
            &changed_files,
            deleted_files,
            include_glob,
            &mut selected_map,
            &mut warnings,
            &mut warnings_seen,
        )
    })?;

    Ok(crate::perf_trace::trace("tests_plan.assemble", || {
        let mut selected_tests: Vec<SelectedTest> = selected_map.into_values().collect();
        for test in &mut selected_tests {
            test.reasons
                .sort_by(|a, b| a.changed_file.cmp(&b.changed_file));
        }
        selected_tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
        warnings.sort_by(|a, b| {
            (&a.file, a.line, &a.r#type, &a.message).cmp(&(&b.file, b.line, &b.r#type, &b.message))
        });

        TestPlan {
            changed_files: Vec::new(),
            selected_tests,
            groups: Vec::new(),
            warnings,
            fallback_triggered: vitest_fallback_reason.is_some(),
            fallback_reason: vitest_fallback_reason,
            ..Default::default()
        }
    }))
}

include!("plan_bfs.rs");
include!("plan_node_names.rs");
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
include!("plan_resources_tests.rs");
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
include!("plan_resource_aggregate_tests.rs");
include!("plan_resource_details.rs");
