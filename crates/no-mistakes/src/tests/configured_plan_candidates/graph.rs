// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
// A discovered test can itself be a helper. For Playwright, the project
// planner already handles named dependencies, but not a separate import.
fn traverse_direct_test(
    framework: super::args::TestFramework,
    graph: &DepGraph,
    start: &NodeId,
) -> bool {
    use super::args::TestFramework::{Cargo, Dotnet, Php, Playwright, Python, Swift};
    match framework {
        Dotnet | Swift | Cargo | Python | Php => true,
        Playwright => graph.dependents_of_node(start).is_some_and(|edges| {
            edges.iter().any(|(_, kind)| {
                *kind != EdgeKind::PlaywrightProjectDependency
                    && dependency_selection_edge_admissible(*kind, true)
            })
        }),
        _ => false,
    }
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
    for changed in changed_files {
        let direct = all_test_set.contains(changed);
        let start_node = NodeId::file(changed);
        if direct && !traverse_direct_test(framework, graph, &start_node) {
            continue;
        }
        let rel_changed = relative_path(root, changed);
        let reachable_tests = if barrels.is_empty() {
            let (hits, parents) = bfs_path_find_set(graph, &start_node, all_test_set);
            hits.into_iter()
                .map(|(test, kinds)| {
                    let path = path_to_test(&test, kinds.len(), &parents);
                    (test, path)
                })
                .collect()
        } else {
            graph.barrel_aware_reverse_bfs(&start_node, all_test_set, &barrels)
        };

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
            if !entry.reasons.contains(&reason) {
                entry.reasons.push(reason);
            }
        }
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
    selected.into_values().collect()
}
struct ReasonContext<'a> {
    root: &'a Path,
    graph: &'a DepGraph,
    warnings: &'a mut Vec<Warning>,
    warnings_seen: &'a mut HashSet<WarningKey>,
}
fn reason_from_path(
    rel_changed: &str,
    test_node: &NodeId,
    path: &[(NodeId, EdgeKind)],
    context: &mut ReasonContext<'_>,
) -> ImpactReason {
    let ReasonContext {
        root,
        graph,
        warnings,
        warnings_seen,
    } = context;
    let mut node_chain = Vec::new();
    let mut reverse_details = Vec::new();
    let mut curr = test_node.clone();
    node_chain.push(slash_node_name(&curr, root));
    for (parent, kind) in path {
        if let Some(file) = curr.as_file() {
            push_resource_diagnostics(graph, root, file, warnings, warnings_seen);
        }
        node_chain.push(slash_node_name(parent, root));
        reverse_details.push(crate::tests::plan::resource_edge_detail(
            graph, &curr, parent, *kind, root,
        ));
        crate::tests::push_edge_warning(root, &curr, parent, *kind, warnings, warnings_seen);
        curr = parent.clone();
    }
    if let Some(file) = curr.as_file() {
        push_resource_diagnostics(graph, root, file, warnings, warnings_seen);
    }
    node_chain.reverse();
    reverse_details.reverse();
    ImpactReason {
        changed_file: rel_changed.to_string(),
        path: node_chain,
        via: path
            .iter()
            .rev()
            .map(|(_, kind)| impact_reason_label(*kind).to_string())
            .collect(),
        via_details: reverse_details,
    }
}
fn path_to_test(test: &NodeId, depth: usize, parents: &PathParents) -> Vec<(NodeId, EdgeKind)> {
    let mut path = Vec::with_capacity(depth);
    let mut current = test;
    while let Some(step) = parents.get(current) {
        path.push(step.clone());
        current = &step.0;
    }
    path
}
