use super::finalize::{attach_targets, sorted_selected_tests, sorted_warnings};
use super::{relative_path, SelectedTest, TestFramework, TestPlan, TestPlanGroupResult};
use crate::configured_plan::vitest_setup_fallback;
use crate::configured_plan_candidates::merge_selected;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::tests::{push_resource_diagnostics, warning_key, Warning, WarningKey};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;
/// Select only framework-owned changed tests and framework-owned tests that
/// directly depend on a changed file. This is intentionally separate from
/// configured planning: its meaning is a one-edge owner query, so group
/// ordering, limits, samples, and fallback policy must not affect it.
pub fn generate_direct_test_owner_plan_with_prepared(
    framework: TestFramework,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
) -> Result<TestPlan> {
    // Graph and discovery borrow the same prepared inputs and can run concurrently.
    let (graph, discovered_tests) =
        no_mistakes_core::perf_trace::trace("tests_plan.graph_and_discovery", || {
            let observer = no_mistakes_core::diagnostics::current();
            rayon::join(
                || {
                    no_mistakes_core::diagnostics::with_observer(observer.clone(), || {
                        no_mistakes_core::diagnostics::with_timing_kind(
                            no_mistakes_core::diagnostics::TimingKind::Parallel,
                            || prepared.graph(),
                        )
                    })
                },
                || {
                    no_mistakes_core::diagnostics::with_observer(observer.clone(), || {
                        no_mistakes_core::diagnostics::with_timing_kind(
                            no_mistakes_core::diagnostics::TimingKind::Parallel,
                            || {
                                no_mistakes_core::perf_trace::trace("tests_plan.discovery", || {
                                    prepared.discover_tests(framework)
                                })
                            },
                        )
                    })
                },
            )
        });
    let graph = graph?;
    let discovered_tests = discovered_tests?;
    crate::plan::threshold::discover_slice(prepared, prepared.args(), &discovered_tests.tests)?;
    let root = &prepared.root;
    let limit = prepared.output.trace_limit(prepared.args());
    let selected = no_mistakes_core::perf_trace::trace("tests_plan.select", || {
        let discovered_set: HashSet<PathBuf> = discovered_tests.tests.iter().cloned().collect();
        let mut selected = BTreeMap::<PathBuf, SelectedTest>::new();
        // A tracked manual deletion can still have a canonical direct owner.
        let removed = matches!(framework, TestFramework::Playwright | TestFramework::Swift)
            .then(|| crate::plan::import_deletions(prepared));
        let deleted = removed.as_ref().unwrap_or(&prepared.collected.deleted);
        let changed_files = prepared
            .changed_files
            .iter()
            .chain(deleted)
            .collect::<BTreeSet<_>>();
        for changed in changed_files {
            let changed_rel = relative_path(root, changed);
            if discovered_set.contains(changed) {
                let mut test = SelectedTest::without_reasons(changed_rel.clone());
                if selected.len() <= limit {
                    test.reasons
                        .push(no_mistakes_core::tests::ImpactReason::new(
                            changed_rel.clone(),
                            vec![changed_rel.clone()],
                            vec!["self".to_string()],
                            Vec::new(),
                        ));
                }
                insert_selection(&mut selected, changed.clone(), test);
            }
            let changed_node = NodeId::file(changed.clone());
            for (dependent, edge) in graph
                .dependents_of_node(&changed_node)
                .into_iter()
                .flatten()
            {
                let NodeId::File(test_path) = dependent else {
                    continue;
                };
                if !discovered_set.contains(test_path.as_ref()) {
                    continue;
                }
                let test_rel = relative_path(root, test_path);
                if selected.len() > limit {
                    selected
                        .entry(test_path.to_path_buf())
                        .or_insert_with(|| SelectedTest::without_reasons(test_rel));
                    continue;
                }
                insert_selection(
                    &mut selected,
                    test_path.to_path_buf(),
                    SelectedTest {
                        kind: None,
                        native_scope: Default::default(),
                        test_file: test_rel.clone(),
                        confidence: no_mistakes_core::tests::plan::path_confidence(&[*edge]),
                        targets: Vec::new(),
                        reasons: vec![no_mistakes_core::tests::ImpactReason::new(
                            changed_rel.clone(),
                            vec![changed_rel.clone(), test_rel],
                            vec![no_mistakes_core::tests::plan::impact_reason_label(*edge)
                                .to_string()],
                            vec![crate::plan::resource_edge_detail(
                                graph,
                                dependent,
                                &changed_node,
                                *edge,
                                root,
                            )],
                        )],
                    },
                );
            }
        }
        selected
    });
    Ok(no_mistakes_core::perf_trace::trace(
        "tests_plan.assemble",
        || {
            let selected_tests = sorted_selected_tests(selected);
            let mut plan = TestPlan {
                changed_files: Vec::new(),
                groups: vec![TestPlanGroupResult {
                    truncation: None,
                    r#type: "direct-test-owner".to_string(),
                    selected: selected_tests
                        .iter()
                        .map(|test| test.test_file.clone())
                        .collect(),
                    remaining: discovered_tests
                        .tests
                        .len()
                        .saturating_sub(selected_tests.len()),
                    limit: None,
                }],
                selected_tests,
                warnings: direct_owner_warnings(framework, prepared, graph),
                ..Default::default()
            };
            attach_targets(&mut plan, root, &discovered_tests);
            plan
        },
    ))
}
/// Reuse the prepared graph's canonical resource diagnostics. Direct-owner
/// plans intentionally skip configured-plan candidate traversal, but dynamic
/// resource calls in changed files are still incomplete reverse-owner facts.
/// The graph and its fact pass have already been initialized above.
fn direct_owner_warnings(
    framework: TestFramework,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
    graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
) -> Vec<Warning> {
    let mut warnings = prepared.tsconfig_warnings(Some(framework));
    let mut warnings_seen: HashSet<WarningKey> = warnings.iter().map(warning_key).collect();
    for changed in prepared
        .changed_files
        .iter()
        .chain(prepared.collected.deleted.iter())
    {
        push_resource_diagnostics(
            graph,
            &prepared.root,
            changed,
            &mut warnings,
            &mut warnings_seen,
        );
    }
    warnings.extend(vitest_setup_fallback::framework_warnings(
        framework,
        &prepared.root,
        prepared.setup_projects(framework),
    ));
    if let Some(facts) = prepared
        .dotnet_facts()
        .filter(|_| framework == TestFramework::Dotnet)
    {
        use no_mistakes_core::tests::plan::dotnet_warnings::extend_with_files;
        let files = prepared.args().warning_files();
        extend_with_files(&mut warnings, &prepared.root, facts, files);
    }
    sorted_warnings(warnings)
}
fn insert_selection(
    selected: &mut BTreeMap<PathBuf, SelectedTest>,
    path: PathBuf,
    next: SelectedTest,
) {
    selected
        .entry(path)
        .and_modify(|existing| merge_selected(existing, &next))
        .or_insert(next);
}
