struct ReasonContext<'a> {
    framework: no_mistakes_core::tests::args::TestFramework,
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
        framework,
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
            push_resource_diagnostics_for_framework(graph, root, file, Some(*framework), warnings, warnings_seen);
        }
        node_chain.push(slash_node_name(parent, root));
        reverse_details.push(no_mistakes_core::tests::plan::resource_edge_detail(
            graph, &curr, parent, *kind, root,
        ));
        no_mistakes_core::tests::push_edge_warning(graph, root, &curr, parent, *kind, warnings, warnings_seen);
        curr = parent.clone();
    }
    if let Some(file) = curr.as_file() {
        push_resource_diagnostics_for_framework(graph, root, file, Some(*framework), warnings, warnings_seen);
    }
    node_chain.reverse();
    reverse_details.reverse();
    ImpactReason::new(
        rel_changed.to_string(),
        node_chain,
        path.iter()
            .rev()
            .map(|(_, kind)| impact_reason_label(*kind).to_string())
            .collect(),
        reverse_details,
    )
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
fn append_angular_reachable_tests(
    graph: &DepGraph,
    start_node: &NodeId,
    all_test_set: &HashSet<PathBuf>,
    php_support: bool,
    reachable_tests: &mut Vec<(NodeId, Vec<(NodeId, EdgeKind)>)>,
) {
    if graph.angular().sets().is_empty() {
        return;
    }
    let (_, base) = search_from(
        graph,
        std::slice::from_ref(start_node),
        all_test_set,
        php_support,
        None,
    );
    for run in crate::plan::angular::angular_runs(graph, start_node, &base, |p| {
        all_test_set.contains(p)
    }) {
        reachable_tests.extend(
            run.hits
                .iter()
                .map(|(t, k)| (t.clone(), path_to_test(t, k.len(), &run.parents))),
        );
    }
}
fn filter_vitest_mock_path<'a>(
    vitest_mocks: Option<&vitest_mocks::VitestMockFilter<'_>>,
    test_path: &Path,
    changed: &Path,
    path: &'a [(NodeId, EdgeKind)],
) -> Option<std::borrow::Cow<'a, [(NodeId, EdgeKind)]>> {
    match vitest_mocks.map(|f| f.check_path(test_path, changed, path)) {
        Some(vitest_mocks::MockPathDecision::Drop) => None,
        Some(vitest_mocks::MockPathDecision::KeepAlternate(replacement)) => {
            Some(std::borrow::Cow::Owned(replacement))
        }
        Some(vitest_mocks::MockPathDecision::KeepOriginal) | None => {
            Some(std::borrow::Cow::Borrowed(path))
        }
    }
}
fn append_coverage_hint_candidates(
    context: CandidateContext<'_>,
    hints: &CoverageHints,
    selected: &mut BTreeMap<String, SelectedTest>,
) {
    if hints.is_empty() {
        return;
    }
    append_removed_id_candidates(
        context.hint_scope(),
        &hints.removed_selectors,
        &hints.selector_dependents,
        EdgeKind::Selector,
        selected,
    );
    append_route_hint_candidates(
        context.hint_scope(),
        &hints.removed_route_paths,
        &hints.route_path_dependents,
        selected,
    );
    append_queue_hint_candidates(
        context.hint_scope(),
        &hints.removed_queue_jobs,
        &hints.queue_job_dependents,
        selected,
    );
    append_removed_id_candidates(
        context.hint_scope(),
        &hints.removed_http_paths,
        &hints.http_path_dependents,
        EdgeKind::HttpCall,
        selected,
    );
}
