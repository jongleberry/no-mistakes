fn collect_generated_source_edges(
    root: &Path,
    declarations: &[crate::config::v2::schema::GeneratedSourceConfig],
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> Vec<Edge> {
    if declarations.is_empty() {
        return Vec::new();
    }
    let mut seen = crate::fx::PathSet::default();
    let mut candidates: Vec<(&Path, String)> = Vec::new();
    for path in graph_files
        .resource_candidates()
        .iter()
        .chain(graph_files.all().iter())
    {
        if seen.insert(path.clone()) {
            let rel = no_mistakes_rule_kernel::paths::relative_slash_path(root, path);
            candidates.push((path.as_path(), rel));
        }
    }
    let mut edges = Vec::new();
    for decl in declarations {
        let Some(inputs_set) = crate::codebase::generated_sources::compile_globset(&decl.inputs)
        else {
            continue;
        };
        let Some(outputs_set) = crate::codebase::generated_sources::compile_globset(&decl.outputs)
        else {
            continue;
        };
        let inputs: Vec<&Path> = candidates
            .iter()
            .filter(|(_, rel)| inputs_set.is_match(rel))
            .map(|(path, _)| *path)
            .collect();
        let outputs: Vec<&Path> = candidates
            .iter()
            .filter(|(_, rel)| outputs_set.is_match(rel))
            .map(|(path, _)| *path)
            .collect();
        for output in &outputs {
            let output_node = NodeId::file_in(interner, output);
            for input in &inputs {
                if output != input {
                    edges.push((
                        output_node.clone(),
                        NodeId::file_in(interner, input),
                        EdgeKind::GeneratedSource,
                    ));
                }
            }
        }
    }
    edges
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_generated_sources_tests.rs"]
mod edge_generated_sources_tests;
