use super::{
    global_config_fallback, relative_path, warnings, Confidence, ImpactReason, PlanArgs,
    SelectedTest, TestPlan, Warning, WarningKey,
};
use crate::tests::configured_plan::lockfile_seeds::{
    native_unreached::{self, untraceable_package_importer_warning},
    package_scope::PackageSubpaths,
    walks::Walks,
};
use crate::tests::configured_plan::native_semantic_seeds::NativeSemanticSeedResult;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::{push_unique_warnings, untraceable_package_dependency_warning};
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_filter::TestFileFilter;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
mod trace;
use trace::{trace_lockfile_seed, LockfileSeedContext};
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
    ctx: DependencySeedContext<'_>,
    state: DependencySeedState<'_>,
) -> Option<TestPlan> {
    let (root, workspace_map) = (&ctx.prepared.root, &ctx.prepared.workspace_map);
    let mut untraceable_dependencies = BTreeSet::new();
    let mut unreached_importers = BTreeSet::new();
    let packages = ctx
        .prepared
        .package_manifest_analysis
        .with_resolution_seeds(&ctx.prepared.lockfile_changed_packages);
    let subpaths = PackageSubpaths::of(ctx.graph, ctx.prepared, &packages);
    // Only a plan without a framework can have symbol nodes in its graph.
    let one_search = ctx.args.framework.is_some() || !ctx.args.include_symbols;
    let starts: Vec<_> = packages
        .iter()
        .map(|change| subpaths.start_nodes(ctx.graph, change, workspace_map, one_search))
        .collect();
    let mut reasons = crate::tests::plan_types::PackageReasons::with_limit(
        ctx.prepared.output.trace_limit(ctx.args),
    );
    let mut walks = Walks::new(&starts);
    for (change, start_nodes) in packages.iter().zip(&starts) {
        let pkg_name = &change.package_name;
        let lockfile_rel = &change.lockfile_rel;
        let mut seeded_any_test = false;
        let mut reached_tests = HashSet::new();
        for start in start_nodes {
            let hits = walks.trace(start, || {
                let seed_ctx = LockfileSeedContext {
                    graph: ctx.graph,
                    test_filter: ctx.test_filter,
                    root,
                    lockfile_rel,
                };
                trace_lockfile_seed(&mut reasons, seed_ctx, start)
            });
            seeded_any_test |= !hits.is_empty();
            for (file, mut hit) in hits {
                reached_tests.insert(file.clone());
                if state.selected_map.len() > ctx.prepared.output.trace_limit(ctx.args) {
                    state
                        .selected_map
                        .entry(file)
                        .or_insert_with(|| SelectedTest::without_reasons(hit.test_file));
                    continue;
                }
                hit.retarget(lockfile_rel);
                state
                    .selected_map
                    .entry(file)
                    .and_modify(|prior| prior.append_evidence(&mut hit))
                    .or_insert(hit);
            }
        }
        if !seeded_any_test && change.warn_if_untraceable {
            untraceable_dependencies.insert((lockfile_rel.to_string(), pkg_name.to_string()));
        } else if seeded_any_test && change.warn_if_untraceable {
            let nodes = subpaths.native.nodes(change);
            let is_test = |path: &std::path::Path| ctx.test_filter.is_match(root, path);
            native_unreached::record_unreached_importer(
                root,
                ctx.graph,
                nodes,
                reached_tests,
                is_test,
                |files| {
                    unreached_importers.insert((
                        lockfile_rel.to_string(),
                        pkg_name.to_string(),
                        files,
                    ));
                },
            );
        }
    }

    if !packages.is_empty() {
        for test in state.selected_map.values_mut() {
            test.dedup_reasons_from(0);
        }
    }
    push_unique_warnings(
        state.warnings,
        untraceable_dependencies
            .iter()
            .map(|(file, pkg)| untraceable_package_dependency_warning(file, pkg))
            .chain(unreached_importers.iter().map(|(file, pkg, files)| {
                untraceable_package_importer_warning(file, pkg, files, ctx.args.warning_files())
            })),
    );
    if let Some((file, _)) = global_config_fallback(ctx.args)
        .then(|| {
            untraceable_dependencies
                .iter()
                .find(|(f, _)| crate::tests::lockfile_changes::native_framework(f).is_none())
        })
        .flatten()
    {
        warnings::extend_analysis_warnings(ctx.prepared, state.warnings, state.warnings_seen);
        return Some(fallback_plan(
            ctx.all_test_files,
            root,
            state.warnings,
            file,
            "transitive dependency",
            format!("`{file}` changed a transitive dependency; falling back to full test suite"),
        ));
    }

    ctx.native_semantic_seeds
        .extend_warnings(state.warnings, state.warnings_seen);
    if global_config_fallback(ctx.args) {
        if let Some(file) = ctx.native_semantic_seeds.first_untraceable() {
            warnings::extend_analysis_warnings(ctx.prepared, state.warnings, state.warnings_seen);
            return Some(fallback_plan(
                ctx.all_test_files,
                root,
                state.warnings,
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
                reasons: vec![ImpactReason::new(
                    file.to_string(),
                    vec![file.to_string(), test_file],
                    vec![via.to_string()],
                    Vec::new(),
                )],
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
