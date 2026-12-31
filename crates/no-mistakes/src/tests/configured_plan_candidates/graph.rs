// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
// A discovered test can itself be a helper. For Playwright, the project
// planner already handles named dependencies, but not a separate import.
fn traverse_direct_test(
    framework: super::args::TestFramework,
    graph: &DepGraph,
    start: &NodeId,
    support: bool,
) -> bool {
    use super::args::TestFramework::{Cargo, Dotnet, Java, Kotlin, Php, Playwright, Python, Swift};
    match framework {
        Dotnet | Swift | Cargo | Python | Php => true,
        // An unresolved JVM runner leaves the base both runnable and inherited.
        Java | Kotlin => support,
        Playwright => graph.dependents_of_node(start).is_some_and(|edges| {
            edges.iter().any(|(_, kind)| {
                *kind != EdgeKind::PlaywrightProjectDependency
                    && dependency_selection_edge_admissible(*kind, true)
            })
        }),
        _ => false,
    }
}

// Only a graph of ordinary static imports with no resource diagnostics
// proves that further paths cannot contribute edge or resource warnings.
fn only_static_imports(graph: &DepGraph) -> bool {
    graph.resource_diagnostics().is_empty()
        && graph.all_files().all(|node| {
            graph.dependencies_of_node(node).is_none_or(|edges| {
                edges.iter().all(|(_, kind)| *kind == EdgeKind::Import)
            })
        })
}

fn graph_candidates(
    group: TestPlanGroupType,
    framework: super::args::TestFramework,
    context: CandidateContext<'_>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) -> Vec<SelectedTest> {
    let CandidateContext {
        root,
        changed_files,
        graph,
        all_test_set,
        used,
        hints,
        ..
    } = context;
    let barrels = graph.barrel_reexport_index();
    let mut selected: BTreeMap<String, SelectedTest> = BTreeMap::new();
    let no_path_warnings = std::cell::LazyCell::new(|| only_static_imports(graph));
    for changed in changed_files {
        if selected.len() > context.reason_limit
            && selected.len() == all_test_set.len()
            && *no_path_warnings
        {
            break;
        }
        let direct = all_test_set.contains(changed);
        let start_node = NodeId::file(changed);
        if direct && !traverse_direct_test(framework, graph, &start_node, context.support.contains(changed)) {
            continue;
        }
        let rel_changed = relative_path(root, changed);
        let php_support = framework == super::args::TestFramework::Php
            && context.support.contains(changed);
        for warning in crate::tests::plan::angular::angular_warnings(graph, root, changed) {
            if warnings_seen.insert(crate::tests::warning_key(&warning)) {
                warnings.push(warning);
            }
        }
        let mut reachable_tests: Vec<_> = if barrels.is_empty() || php_support {
            let (hits, parents) = search_from(
                graph, std::slice::from_ref(&start_node), all_test_set, php_support,
            );
            hits.into_iter()
                .map(|(test, kinds)| {
                    let path = path_to_test(&test, kinds.len(), &parents);
                    (test, path)
                })
                .collect()
        } else {
            graph.barrel_aware_reverse_bfs(&start_node, all_test_set, &barrels)
        };
        // Unit-test runs whose build replaces a reached file continue from the
        // original's importers, each in a walk of its own.
        if !graph.angular().sets().is_empty() {
            let (_, base) = search_from(
                graph, std::slice::from_ref(&start_node), all_test_set, php_support,
            );
            let is_test = |path: &Path| all_test_set.contains(path);
            for run in crate::tests::plan::angular::angular_runs(graph, &start_node, &base, is_test) {
                for (test, kinds) in &run.hits {
                    reachable_tests.push((test.clone(), path_to_test(test, kinds.len(), &run.parents)));
                }
            }
        }

        for (test_node, path) in reachable_tests {
            // Paths run back to the seed. Leave named first hops to the project planner.
            if direct
                && framework == super::args::TestFramework::Playwright
                && matches!(
                    path.last(),
                    Some((_, EdgeKind::PlaywrightProjectDependency))
                )
            {
                continue;
            }
            let edge_path: Vec<_> = path.iter().map(|(_, kind)| *kind).collect();
            let NodeId::File(test_path) = &test_node else {
                continue;
            };

            let is_coverage = coverage_group::is_browser_coverage(framework, &edge_path);
            if (group == TestPlanGroupType::Coverage) != is_coverage {
                continue;
            }
            let rel_test = relative_path(root, test_path);
            if used.contains(&rel_test) {
                continue;
            }
            if selected.len() > context.reason_limit {
                crate::tests::plan::trace_changed::collect_path_warnings(
                    graph, root, &test_node, path.iter(), warnings, warnings_seen,
                );
                selected.entry(rel_test.clone()).or_insert_with(|| SelectedTest::without_reasons(rel_test));
                continue;
            }
            let reason = reason_from_path(
                &rel_changed,
                &test_node,
                &path,
                &mut ReasonContext {
                    root,
                    graph,
                    warnings,
                    warnings_seen,
                },
            );
            let confidence = path_confidence(&edge_path);
            let entry = selected
                .entry(rel_test.clone())
                .or_insert_with(|| SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file: rel_test,
                    confidence,
                    targets: Vec::new(),
                    reasons: Vec::new(),
                });
            if confidence > entry.confidence {
                entry.confidence = confidence;
            }
            entry.reasons.push(reason);
        }
    }
    if framework == super::args::TestFramework::Kotlin && group == TestPlanGroupType::Dependencies {
        kotlin_extensions::add_possible(context, &mut selected);
    }
    if group == TestPlanGroupType::Coverage && !hints.is_empty() {
        append_removed_id_candidates(
            context.hint_scope(),
            &hints.removed_selectors,
            &hints.selector_dependents,
            EdgeKind::Selector,
            &mut selected,
        );
        append_route_hint_candidates(
            context.hint_scope(),
            &hints.removed_route_paths,
            &hints.route_path_dependents,
            &mut selected,
        );
        append_queue_hint_candidates(
            context.hint_scope(),
            &hints.removed_queue_jobs,
            &hints.queue_job_dependents,
            &mut selected,
        );
        append_removed_id_candidates(
            context.hint_scope(),
            &hints.removed_http_paths,
            &hints.http_path_dependents,
            EdgeKind::HttpCall,
            &mut selected,
        );
    }
    selected
        .into_values()
        .map(SelectedTest::unique_reasons)
        .collect()
}
include!("reason.rs");
