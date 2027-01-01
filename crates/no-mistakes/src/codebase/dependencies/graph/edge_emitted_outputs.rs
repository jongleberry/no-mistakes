fn collect_emitted_output_edges(edge_inputs: &GraphEdgeBuildInputs<'_>) -> Vec<Edge> {
    if !edge_inputs.plan.emitted_outputs {
        return Vec::new();
    }
    let computed;
    let pairs: &[(PathBuf, PathBuf)] = match edge_inputs.graph_files.precomputed_emitted_pairs() {
        Some(pairs) => pairs,
        None => {
            let Some(catalog) = edge_inputs.tsconfig_catalog else {
                return Vec::new();
            };
            if !catalog.has_emit_layouts() {
                return Vec::new();
            }
            let source_candidates = edge_inputs.graph_files.emitted_source_candidates();
            computed = catalog.emitted_outputs(source_candidates.as_ref());
            &computed
        }
    };
    if pairs.is_empty() {
        return Vec::new();
    }
    let mut edges = Vec::new();
    for (source, emitted) in pairs {
        let Some(visible_emitted) = edge_inputs.graph_files.visible_path(emitted) else {
            continue;
        };
        edges.push((
            NodeId::file_in(&edge_inputs.interner, visible_emitted),
            NodeId::file_in(&edge_inputs.interner, source),
            EdgeKind::EmittedOutput,
        ));
    }
    edges
}
