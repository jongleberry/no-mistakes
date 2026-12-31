use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::EdgeKind;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::test_filter::TestFileFilter;
pub use no_mistakes_core::tests::plan::{
    dotnet_warnings, impact_reason_label, path_confidence, relative_path, slash_node_name,
    PathParents, ReachableTestPaths,
};
use no_mistakes_core::tests::{
    push_resource_diagnostics, via_details_from_edges, warning_key, Confidence, ImpactEdgeDetail,
    ImpactReason, PlanArgs, ResourceCallSite, SelectedTest, TestPlan, Warning, WarningKey,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub use changed_inventory::generate_plan_with_prepared;
pub mod deleted_imports;
pub use deleted_imports::{configured_deleted_imports, deleted_group_candidates, import_deletions};
include!("plan/bfs.rs");
include!("plan/extra_inputs.rs");
include!("plan/resource_details.rs");
use deleted_trace::trace_deleted_files;
use entrypoints::global_config_fallback;
pub use global_config::global_config_trigger;
pub use no_mistakes_core::tests::plan::{size, FullSuiteThreshold};
pub use run::run;
pub mod symfony;
pub mod trace_changed;

/// Key `selected_map` with native OS path semantics so distinct Unix backslash filenames stay separate.
pub fn merge_selected_by_test_file(
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    candidate: &SelectedTest,
) {
    selected_map
        .entry(no_mistakes_core::config::resolve(
            root,
            Path::new(&candidate.test_file),
        ))
        .and_modify(|existing| {
            crate::configured_plan_candidates::merge_selected(existing, candidate);
        })
        .or_insert_with(|| candidate.clone());
}

mod changed_inventory;
pub mod changes;
mod deleted_trace;
mod dependency_seeds;
mod entrypoints;
mod fallback;
mod framework;
pub mod global_config;
mod launch_warnings;
mod run;
pub mod size_comment;
mod swift_warnings;
pub mod threshold;
mod unaccounted;
mod unconfigured_runner;
pub mod unread_sources;
mod vitest_setup;
mod warnings;

include!("plan/generate.rs");

fn generate_plan_with_prepared_inner(
    args: &PlanArgs,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
    include_glob: &GlobMatcher,
    cargo_view: &mut Option<crate::configured_plan::CargoPlanView>,
    timing: Option<&mut crate::timing::TimingTracker>,
) -> Result<TestPlan> {
    let root = &prepared.root;
    let collected = &prepared.collected;
    if let Some(framework) = args.framework {
        return framework::generate_framework_plan(args, prepared, framework, cargo_view, timing);
    }
    let changed_files = prepared.planning_changed_files(None);
    let deleted_files = &collected.deleted;
    if let Some(plan) = no_mistakes_core::perf_trace::trace("tests_plan.fallback", || {
        fallback::global_fallback_plan(args, prepared, &changed_files)
    }) {
        threshold::discover_fallback(prepared, include_glob, &plan);
        return Ok(plan);
    }
    let (graph, json_assets) = prepared.graph_with_json_assets()?;
    let (test_filter, all_test_files, native_test_set) =
        no_mistakes_core::perf_trace::trace("tests_plan.discovery", || -> Result<_> {
            let test_filter = prepared.test_filter().clone();
            let all_test_files = global_config::discover_all_tests_from_prepared(prepared);
            let mut native_test_set = HashSet::new();
            for framework in [
                no_mistakes_core::tests::TestFramework::Swift,
                no_mistakes_core::tests::TestFramework::Dotnet,
            ] {
                native_test_set.extend(prepared.discover_tests(framework)?.tests);
            }
            Ok((test_filter, all_test_files, native_test_set))
        })?;
    let (mut selected_map, mut warnings, mut warnings_seen, native_semantic_seeds) =
        no_mistakes_core::perf_trace::trace("tests_plan.select", || {
            let mut seed_files = native_test_set.clone();
            seed_files.extend(all_test_files.iter().cloned());
            threshold::discover_union(prepared, include_glob, &seed_files);
            let native_semantic_seeds =
                crate::configured_plan::native_semantic_seeds::native_semantic_seed_candidates(
                    root,
                    prepared,
                    graph,
                    &seed_files,
                    None,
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

    if let Some(fallback_plan) = no_mistakes_core::perf_trace::trace("tests_plan.fallback", || {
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

    no_mistakes_core::perf_trace::trace("tests_plan.select", || -> Result<()> {
        warnings::extend_analysis_warnings(prepared, &mut warnings, &mut warnings_seen);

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

        entrypoints::trace_entrypoints(
            &args.entrypoints,
            &args.entrypoint_symbols,
            graph,
            &test_filter,
            root,
            &mut selected_map,
            args.include_symbols,
        )?;
        let output = (&mut selected_map, &mut warnings, Some(include_glob));
        crate::storage_dependents::for_plan(prepared, args, &changed_files, output)
    })?;

    let vitest_fallback_reason =
        no_mistakes_core::perf_trace::trace("tests_plan.fallback", || {
            vitest_setup::apply_union_fallback(
                prepared,
                &changed_files,
                deleted_files,
                include_glob,
                &mut selected_map,
                &mut warnings,
                &mut warnings_seen,
            )
        })?;

    Ok(no_mistakes_core::perf_trace::trace(
        "tests_plan.assemble",
        || {
            let mut selected_tests: Vec<SelectedTest> = selected_map.into_values().collect();
            for test in &mut selected_tests {
                test.reasons
                    .sort_by(|a, b| a.changed_file.cmp(&b.changed_file));
            }
            selected_tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
            warnings.sort_by(|a, b| {
                (&a.file, a.line, &a.r#type, &a.message)
                    .cmp(&(&b.file, b.line, &b.r#type, &b.message))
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
        },
    ))
}
