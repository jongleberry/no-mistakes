// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
// A discovered test can itself be a helper. For Playwright, the project
// planner already handles named dependencies, but not a separate import.
fn traverse_direct_test(
    framework: no_mistakes_core::tests::args::TestFramework,
    graph: &DepGraph,
    start: &NodeId,
    support: bool,
) -> bool {
    use no_mistakes_core::tests::args::TestFramework::{Cargo, Dotnet, Java, Kotlin, Php, Playwright, Python, Swift};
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
    framework: no_mistakes_core::tests::args::TestFramework,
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
    let mut inputs = dotnet_inputs::InputScope::default();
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
        let php_support = framework == no_mistakes_core::tests::args::TestFramework::Php
            && context.support.contains(changed);
        crate::plan::angular::push_angular_warnings(graph, root, changed, warnings, warnings_seen);
        let mut reachable_tests: Vec<_> = if barrels.is_empty() || php_support {
            let scope = context.dotnet
                .filter(|_| framework == no_mistakes_core::tests::args::TestFramework::Dotnet)
                .and_then(|(facts, _)| dotnet_links::Scope::new(facts, changed));
            let (hits, parents) = search_from(
                graph, std::slice::from_ref(&start_node), all_test_set, php_support, scope.as_ref(),
            );
            hits.into_iter().map(|(test, kinds)| (test.clone(), path_to_test(&test, kinds.len(), &parents))).collect()
        } else {
            graph.barrel_aware_reverse_bfs(&start_node, all_test_set, &barrels)
        };
        if !graph.angular().sets().is_empty() {
            let (_, base) = search_from(graph, std::slice::from_ref(&start_node), all_test_set, php_support, None);
            for run in crate::plan::angular::angular_runs(graph, &start_node, &base, |p| all_test_set.contains(p)) {
                reachable_tests.extend(run.hits.iter().map(|(t, k)| (t.clone(), path_to_test(t, k.len(), &run.parents))));
            }
        }

        let owners = context.dotnet.filter(|_| framework == no_mistakes_core::tests::args::TestFramework::Dotnet)
            .and_then(|(facts, _)| dotnet_inputs::input_projects(graph, facts, changed));
        for (test_node, path) in reachable_tests {
            // Paths run back to the seed. Leave named first hops to the project planner.
            if direct
                && framework == no_mistakes_core::tests::args::TestFramework::Playwright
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

            if let (Some(projects), Some(owners)) = (context.dotnet, &owners) {
                if !edge_path.contains(&EdgeKind::Resource)
                    && !inputs.reaches(root, projects, owners, test_path)
                {
                    continue;
                }
            }
            let is_coverage = coverage_group::is_browser_coverage(framework, &edge_path);
            if (group == TestPlanGroupType::Coverage) != is_coverage {
                continue;
            }
            let rel_test = relative_path(root, test_path);
            if used.contains(&rel_test) {
                continue;
            }
            let path = match context.vitest_mocks.map(|f| f.check_path(test_path.as_ref(), changed, &path)) {
                Some(vitest_mocks::MockPathDecision::Drop) => continue,
                Some(vitest_mocks::MockPathDecision::KeepAlternate(replacement)) => std::borrow::Cow::Owned(replacement),
                Some(vitest_mocks::MockPathDecision::KeepOriginal) | None => std::borrow::Cow::Borrowed(path.as_slice()),
            };
            let edge_path: Vec<_> = path.iter().map(|(_, kind)| *kind).collect();
            if selected.len() > context.reason_limit {
                crate::plan::trace_changed::collect_path_warnings_for_framework(
                    graph, root, Some(framework), &test_node, path.iter(), warnings, warnings_seen,
                );
                selected.entry(rel_test.clone()).or_insert_with(|| SelectedTest::without_reasons(rel_test));
                continue;
            }
            let reason = reason_from_path(
                &rel_changed,
                &test_node,
                &path,
                &mut ReasonContext {
                    framework,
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
    if framework == no_mistakes_core::tests::args::TestFramework::Kotlin && group == TestPlanGroupType::Dependencies {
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
