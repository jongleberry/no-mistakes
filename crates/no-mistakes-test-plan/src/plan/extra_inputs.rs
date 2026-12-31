/// Key `selected_map` with native OS path semantics so distinct Unix backslash filenames stay separate.
pub fn merge_selected_by_test_file(
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    candidate: &SelectedTest,
) {
    selected_map
        .entry(no_mistakes_core::config::resolve(
            root,
            Path::new(&candidate.test_file),
        ))
        .and_modify(|existing| merge_selected(existing, candidate))
        .or_insert_with(|| candidate.clone());
}

pub(crate) fn trace_deleted_importer(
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

include!("extra_inputs/neighbors.rs");

#[doc(hidden)]
pub fn add_deleted_direct(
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
        crate::setup_candidates::Trace::from_node(&start, &parents, rel_deleted).deleted();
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

#[doc(hidden)]
pub fn trace_deleted_importer_generic(
    importer: &Path,
    deleted: &str,
    graph: &DepGraph,
    test_filter: &TestFileFilter,
    root: &Path,
    selected: &mut HashMap<PathBuf, SelectedTest>,
) {
    let mut hooks = deleted_imports::HookScope::Generic;
    trace_deleted_importer(importer, deleted, graph, test_filter, root, selected, &mut hooks);
}

#[doc(hidden)]
pub fn deleted_transitive_via_details(edge_path: &[EdgeKind]) -> Vec<Option<ImpactEdgeDetail>> {
    std::iter::once(None)
        .chain(via_details_from_edges(edge_path))
        .collect()
}
