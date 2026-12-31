use super::{
    bfs_path_find, changed_start_nodes, impact_reason_label, path_confidence,
    push_resource_diagnostics, relative_path, resource_edge_detail, slash_node_name, Confidence,
    DepGraph, HashMap, HashSet, ImpactReason, NodeId, Path, PathBuf, PlanArgs, SelectedTest,
    TestFileFilter, Warning, WarningKey,
};

pub struct TraceChangedContext<'a> {
    pub limit: usize,
    pub args: &'a PlanArgs,
    pub graph: &'a DepGraph,
    pub test_filter: &'a TestFileFilter,
    pub root: &'a Path,
    pub changed_files: &'a [PathBuf],
}

pub struct TraceChangedState<'a> {
    pub selected_map: &'a mut HashMap<PathBuf, SelectedTest>,
    pub warnings: &'a mut Vec<Warning>,
    pub warnings_seen: &'a mut HashSet<WarningKey>,
}

pub fn trace_changed_files(context: TraceChangedContext<'_>, state: TraceChangedState<'_>) {
    let TraceChangedContext {
        limit,
        args,
        graph,
        test_filter,
        root,
        changed_files,
    } = context;
    let TraceChangedState {
        selected_map,
        warnings,
        warnings_seen,
    } = state;
    // 4. Trace each changed file
    for changed in changed_files {
        crate::tests::storage_candidates::select(root, graph, test_filter, changed, selected_map);
        let basename = changed.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if no_mistakes::codebase::lockfile::detect_planning_manager(basename).is_some()
            || no_mistakes::codebase::lockfile::is_binary_lockfile(basename)
        {
            continue;
        }

        let rel_changed = relative_path(root, changed);

        // Dynamic resource calls are intentionally edge-less. A changed
        // consumer remains relevant even when no static path reaches a test.
        push_resource_diagnostics(graph, root, changed, warnings, warnings_seen);

        // If the changed file is a test file itself, select it directly
        if test_filter.is_match(root, changed) {
            let detailed = selected_map.len() <= limit;
            let entry = selected_map
                .entry(changed.clone())
                .or_insert_with(|| SelectedTest::without_reasons(rel_changed.clone()));
            entry.confidence = Confidence::High;
            if detailed {
                entry.reasons.push(ImpactReason::new(
                    rel_changed.clone(),
                    vec![rel_changed.clone()],
                    vec!["self".to_string()],
                    Vec::new(),
                ));
            }
            if !test_filter.trace_test_consumers(root, changed)
                && !graph.is_playwright_prerequisite(changed)
            {
                continue;
            }
        }

        for warning in super::angular::angular_warnings(graph, root, changed) {
            if warnings_seen.insert(super::warning_key(&warning)) {
                warnings.push(warning);
            }
        }

        for start_node in changed_start_nodes(graph, changed, args.include_symbols) {
            let (reachable_tests, base_parents) =
                bfs_path_find(graph, &start_node, test_filter, root);
            // Unit-test runs whose build replaces a reached file continue from
            // the original's importers, each in a walk of its own.
            let extra = super::angular::angular_runs(graph, &start_node, &base_parents, |path| {
                test_filter.is_match(root, path)
            });
            let mut batches = vec![(reachable_tests, &base_parents)];
            batches.extend(extra.iter().map(|run| (run.hits.clone(), &run.parents)));

            for (reachable_tests, path_parents) in batches {
            for (test_node, edge_path) in reachable_tests {
                let test_path = match &test_node {
                    NodeId::File(p) => p.to_path_buf(),
                    _ => continue,
                };
                if selected_map.len() > limit {
                    let steps =
                        std::iter::successors(path_parents.get(&test_node), |(parent, _)| {
                            path_parents.get(parent)
                        });
                    collect_path_warnings(graph, root, &test_node, steps, warnings, warnings_seen);
                    selected_map.entry(test_path.clone()).or_insert_with(|| {
                        SelectedTest::without_reasons(relative_path(root, &test_path))
                    });
                    continue;
                }
                let rel_test = relative_path(root, &test_path);

                // Compute confidence of the path
                let path_conf = path_confidence(&edge_path);

                // Reconstruct path node chain and collect warnings in a single pass
                let mut node_chain = Vec::new();
                let mut reverse_details = Vec::new();
                let mut curr = test_node;
                node_chain.push(slash_node_name(&curr, root));

                while let Some((parent, kind)) = path_parents.get(&curr) {
                    if let Some(file) = curr.as_file() {
                        push_resource_diagnostics(graph, root, file, warnings, warnings_seen);
                    }
                    node_chain.push(slash_node_name(parent, root));
                    reverse_details.push(resource_edge_detail(graph, &curr, parent, *kind, root));

                    crate::tests::push_edge_warning(
                        root,
                        &curr,
                        parent,
                        *kind,
                        warnings,
                        warnings_seen,
                    );
                    curr = parent.clone();
                }
                if let Some(file) = curr.as_file() {
                    push_resource_diagnostics(graph, root, file, warnings, warnings_seen);
                }
                node_chain.reverse();
                reverse_details.reverse();

                let via_strings: Vec<String> = edge_path
                    .iter()
                    .map(|k| impact_reason_label(*k).to_string())
                    .collect();

                let reason = ImpactReason::new(
                    rel_changed.clone(),
                    node_chain,
                    via_strings,
                    reverse_details,
                );

                let entry = selected_map
                    .entry(test_path)
                    .or_insert_with(|| SelectedTest {
                        kind: None,
                        native_scope: Default::default(),
                        test_file: rel_test.clone(),
                        confidence: path_conf,
                        targets: Vec::new(),
                        reasons: Vec::new(),
                    });

                // Update confidence to the highest among paths
                if path_conf > entry.confidence {
                    entry.confidence = path_conf;
                }

                entry.reasons.push(reason);
            }
            }
        }
    }
    for test in selected_map.values_mut() {
        test.dedup_reasons_from(0);
    }
}

/// Follow the same edges as a detailed reason without allocating display paths.
pub(in crate::tests) fn collect_path_warnings<'a>(
    graph: &DepGraph,
    root: &Path,
    mut current: &'a NodeId,
    path: impl Iterator<Item = &'a (NodeId, super::EdgeKind)>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    for (parent, kind) in path {
        if let Some(file) = current.as_file() {
            push_resource_diagnostics(graph, root, file, warnings, seen);
        }
        crate::tests::push_edge_warning(root, current, parent, *kind, warnings, seen);
        current = parent;
    }
    if let Some(file) = current.as_file() {
        push_resource_diagnostics(graph, root, file, warnings, seen);
    }
}
