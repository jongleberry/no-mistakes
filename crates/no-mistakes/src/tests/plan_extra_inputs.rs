pub(crate) fn trace_deleted_files(
    prepared: &super::prepared_plan::PreparedTestPlanRequest,
    graph: &DepGraph,
    test_filter: &TestFileFilter,
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) {
    for deleted in &import_deletions(prepared) {
        crate::tests::storage_candidates::select(root, graph, test_filter, deleted, selected_map);
        let start_node = NodeId::file(deleted.clone());
        let rel_deleted = relative_path(root, deleted);
        if let Some(neighbors) = graph.dependents_of_node(&start_node) {
            for (neighbor, _kind) in neighbors {
                let NodeId::File(neighbor_path) = neighbor else {
                    continue;
                };
                trace_deleted_importer(
                    neighbor_path, &rel_deleted, graph, test_filter, root, selected_map,
                    &mut deleted_imports::HookScope::Generic,
                );
            }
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

fn owner_widened_neighbor_allowed(
    root: &Path,
    test_filter: &TestFileFilter,
    graph: &DepGraph,
    (owner, neighbor): (&NodeId, &NodeId),
    neighbors: crate::codebase::dependencies::graph::DepNeighbors<'_>,
) -> bool {
    let (NodeId::File(declaration), NodeId::File(path)) = (owner, neighbor) else {
        return false;
    };
    // An intermediate declaration may re-export the changed symbol. Its
    // possible reader has only a file link, even when it exports a function.
    test_filter.is_match(root, path)
        || graph.may_read_versioned_declaration(path, declaration)
        || (!has_symbol_neighbor_for_file(path, neighbors) && !file_has_owned_symbol(graph, path))
}

fn has_symbol_neighbor_for_file(
    path: &Path,
    neighbors: crate::codebase::dependencies::graph::DepNeighbors<'_>,
) -> bool {
    neighbors.iter().any(
        |(candidate, _)| matches!(candidate, NodeId::Symbol { file, .. } if file.as_ref() == path),
    )
}

fn file_has_owned_symbol(graph: &DepGraph, path: &Path) -> bool {
    let file = path.to_path_buf();
    graph
        .dependencies_of_node(&NodeId::file(file.clone()))
        .is_some_and(|deps| {
            deps.iter().any(|(candidate, _)| {
                matches!(candidate, NodeId::Symbol { file: symbol_file, .. } if symbol_file.as_ref() == file.as_path())
            })
        })
}

fn add_deleted_direct(
    neighbor_path: &Path,
    rel_deleted: &str,
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
) {
    let rel_test = relative_path(root, neighbor_path);
    let reason = ImpactReason {
        changed_file: rel_deleted.to_string(),
        path: vec![rel_deleted.to_string(), rel_test.clone()],
        via: vec!["deleted-dependency".to_string()],
        via_details: Vec::new(),
    };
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
    if !entry.reasons.contains(&reason) {
        entry.reasons.push(reason);
    }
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
    let trace = crate::tests::setup_candidates::Trace::from_node(&start, &parents, rel_deleted).deleted();
    match hooks {
        deleted_imports::HookScope::Generic => { trace.merge(root, graph, test_filter, selected_map); }
        deleted_imports::HookScope::Playwright(discovered, targeted, possible, prerequisites) => {
            targeted.extend(trace.candidates(root, graph, Some(discovered), None));
            // Keep possible prerequisites separate from proven discovery targets.
            for test in std::iter::once(neighbor_path).chain(parents.keys().filter_map(NodeId::as_file)) {
                if prerequisites.contains(test) {
                    add_deleted_direct(test, rel_deleted, root, possible);
                }
            }
        }
        deleted_imports::HookScope::Other => {}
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
        let reason = ImpactReason {
            changed_file: rel_deleted.to_string(),
            path: node_chain,
            via: via_strings,
            via_details: deleted_transitive_via_details(&edge_path),
        };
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
        if !entry.reasons.contains(&reason) {
            entry.reasons.push(reason);
        }
    }
}

fn deleted_transitive_via_details(edge_path: &[EdgeKind]) -> Vec<Option<ImpactEdgeDetail>> {
    std::iter::once(None)
        .chain(via_details_from_edges(edge_path))
        .collect()
}

include!("plan_extra_inputs/entrypoints.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "plan_extra_inputs_tests.rs"]
mod tests;
