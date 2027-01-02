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
