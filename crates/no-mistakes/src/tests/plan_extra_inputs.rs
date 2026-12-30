pub fn trace_deleted_files(
    prepared: &super::prepared_plan::PreparedTestPlanRequest,
    graph: &DepGraph,
    test_filter: &TestFileFilter,
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) {
    let deletions = import_deletions(prepared);
    for deleted in &deletions {
        crate::tests::storage_candidates::select(root, graph, test_filter, deleted, selected_map);
        let start_node = NodeId::file(deleted.clone());
        let rel_deleted = relative_path(root, deleted);
        if let Some(neighbors) = graph.dependents_of_node(&start_node) {
            for (neighbor, _kind) in neighbors {
                let NodeId::File(neighbor_path) = neighbor else {
                    continue;
                };
                let hooks = &mut deleted_imports::HookScope::Generic;
                trace_deleted_importer(
                    neighbor_path,
                    &rel_deleted,
                    graph,
                    test_filter,
                    root,
                    selected_map,
                    hooks,
                );
            }
        }
    }
    if !deletions.is_empty() {
        for test in selected_map.values_mut() {
            test.dedup_reasons_from(0);
        }
    }
    // A manual input has no diff status, even when its tracked file is missing.
    for deleted in &prepared.collected.deleted {
        let rel_deleted = relative_path(root, deleted);
        let warn = Warning {
            r#type: "deleted-file".to_string(),
            message: format!("File `{}` was deleted.", rel_deleted),
            file: rel_deleted,
            line: None,
        };
        if warnings_seen.insert(warning_key(&warn)) {
            warnings.push(warn);
        }
    }
}

fn trace_deleted_importer(
    importer: &Path,
    deleted: &str,
    graph: &DepGraph,
    test_filter: &TestFileFilter,
    root: &Path,
    selected: &mut HashMap<PathBuf, SelectedTest>,
    hooks: &mut deleted_imports::HookScope<'_>,
) {
    if test_filter.is_match(root, importer) {
        add_deleted_direct(importer, deleted, root, selected);
    }
    add_deleted_transitive(importer, deleted, graph, test_filter, root, selected, hooks);
}

include!("plan_extra_inputs/neighbors.rs");

fn add_deleted_direct(
    neighbor_path: &Path,
    rel_deleted: &str,
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
) {
    let rel_test = relative_path(root, neighbor_path);
    let reason = ImpactReason::new(
        rel_deleted.to_string(),
        vec![rel_deleted.to_string(), rel_test.clone()],
        vec!["deleted-dependency".to_string()],
        Vec::new(),
    );
    let entry = selected_map
        .entry(neighbor_path.to_path_buf())
        .or_insert_with(|| SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: rel_test,
            confidence: Confidence::High,
            targets: Vec::new(),
            reasons: Vec::new(),
        });
    entry.reasons.push(reason);
}

fn add_deleted_transitive(
    neighbor_path: &Path,
    rel_deleted: &str,
    graph: &DepGraph,
    test_filter: &TestFileFilter,
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    hooks: &mut deleted_imports::HookScope<'_>,
) {
    let start = NodeId::file(neighbor_path);
    let (reachable, parents) = bfs_path_find(graph, &start, test_filter, root);
    let trace =
        crate::tests::setup_candidates::Trace::from_node(&start, &parents, rel_deleted).deleted();
    use deleted_imports::HookScope;
    match hooks {
        HookScope::Generic | HookScope::Recover(..) => {
            trace.merge(root, graph, test_filter, selected_map);
        }
        HookScope::Playwright(discovered, targeted, ..) => {
            targeted.extend(trace.candidates(root, graph, Some(discovered), None));
        }
        HookScope::Other => {}
    }
    if let HookScope::Recover(possible, seeds) | HookScope::Playwright(_, _, possible, seeds) =
        hooks
    {
        for test in std::iter::once(neighbor_path).chain(parents.keys().filter_map(NodeId::as_file))
        {
            if seeds.contains(test) {
                add_deleted_direct(test, rel_deleted, root, possible);
            }
        }
    }
    for (test_node, edge_path) in reachable {
        let NodeId::File(test_path) = &test_node else {
            continue;
        };
        let rel_test = relative_path(root, test_path);
        let path_conf = path_confidence(&edge_path);
        let mut node_chain = vec![slash_node_name(&test_node, root)];
        let mut curr = test_node.clone();
        while let Some((parent, _)) = parents.get(&curr) {
            node_chain.push(slash_node_name(parent, root));
            curr = parent.clone();
        }
        node_chain.push(rel_deleted.to_string());
        node_chain.reverse();
        let via_strings: Vec<String> = std::iter::once("deleted-dependency".to_string())
            .chain(
                edge_path
                    .iter()
                    .map(|k| impact_reason_label(*k).to_string()),
            )
            .collect();
        let reason = ImpactReason::new(
            rel_deleted.to_string(),
            node_chain,
            via_strings,
            deleted_transitive_via_details(&edge_path),
        );
        let entry = selected_map
            .entry(test_path.to_path_buf())
            .or_insert_with(|| SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: rel_test,
                confidence: path_conf,
                targets: Vec::new(),
                reasons: Vec::new(),
            });
        if path_conf > entry.confidence {
            entry.confidence = path_conf;
        }
        entry.reasons.push(reason);
    }
}

fn deleted_transitive_via_details(edge_path: &[EdgeKind]) -> Vec<Option<ImpactEdgeDetail>> {
    std::iter::once(None)
        .chain(via_details_from_edges(edge_path))
        .collect()
}

fn next_project_root(path: &Path) -> bool {
    path.join("app").is_dir()
        || path.join("pages").is_dir()
        || path.join("src").join("app").is_dir()
        || path.join("src").join("pages").is_dir()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "plan_extra_inputs_tests.rs"]
mod tests;
