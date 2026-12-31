// no-mistakes-disable-file test-correspondence: production helpers included by the planner.
fn owner_widened_neighbor_allowed(
    root: &Path,
    test_filter: &TestFileFilter,
    graph: &DepGraph,
    (owner, neighbor): (&NodeId, &NodeId),
    neighbors: no_mistakes_core::codebase::dependencies::graph::DepNeighbors<'_>,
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
    neighbors: no_mistakes_core::codebase::dependencies::graph::DepNeighbors<'_>,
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
