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
    for (index, decl) in declarations.iter().enumerate() {
        let label = decl.name.as_deref().map_or_else(
            || format!("generatedSources[{index}]"),
            |name| format!("generatedSources[{index}] ({name})"),
        );
        let inputs = generated_matches(&candidates, &decl.inputs, &label, "inputs");
        let outputs = generated_matches(&candidates, &decl.outputs, &label, "outputs");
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

// Track every matching pattern, including overlapping globs, while adding
// each file only once to the output × input product.
fn generated_matches<'a>(
    candidates: &[(&'a Path, String)],
    patterns: &[String],
    label: &str,
    field: &str,
) -> Vec<&'a Path> {
    let Some(set) = crate::codebase::generated_sources::compile_globset(patterns) else {
        return Vec::new();
    };
    let mut matched = vec![false; patterns.len()];
    let mut indices = Vec::new();
    let mut files = Vec::new();
    for (path, relative) in candidates {
        set.matches_into(relative, &mut indices);
        if !indices.is_empty() {
            files.push(*path);
            for &index in &indices {
                matched[index] = true;
            }
        }
    }
    for (index, pattern) in patterns.iter().enumerate() {
        if !matched[index] {
            eprintln!(
                "warning: {label}.{field}[{index}] pattern `{pattern}` matched no files. Check the path and Git ignore rules, or use `dir/**` for a directory."
            );
        }
    }
    files
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_generated_sources_tests.rs"]
mod edge_generated_sources_tests;
