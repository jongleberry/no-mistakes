fn collect_emitted_output_edges(edge_inputs: &GraphEdgeBuildInputs<'_>) -> Vec<Edge> {
    if !edge_inputs.plan.emitted_outputs {
        return Vec::new();
    }
    let Some(catalog) = edge_inputs.tsconfig_catalog else {
        return Vec::new();
    };
    if !catalog.has_emit_layouts() {
        return Vec::new();
    }
    let mut edges = Vec::new();
    for source in edge_inputs.graph_files.indexable() {
        let Some(emitted) = catalog.emitted_output_for(source) else {
            continue;
        };
        let Some(visible_emitted) = edge_inputs.graph_files.visible_path(&emitted) else {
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
