fn collect_generated_source_edges(
    root: &Path,
    declarations: &[crate::config::v2::schema::GeneratedSourceConfig],
    graph_files: &GraphFiles,
    lookup: Option<&GeneratedSourceLookup<'_>>,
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
    let mut inputs_by_decl = Vec::with_capacity(declarations.len());
    let mut outputs_by_decl = Vec::with_capacity(declarations.len());
    let mut output_matched_by_decl = Vec::with_capacity(declarations.len());
    for (index, decl) in declarations.iter().enumerate() {
        let label = generated_decl_label(index, decl);
        let (inputs, input_matched) = match_generated_patterns(&candidates, &decl.inputs);
        warn_unmatched_patterns(&decl.inputs, &input_matched, &label, "inputs");
        let (outputs, output_matched) = match_generated_patterns(&candidates, &decl.outputs);
        inputs_by_decl.push(inputs);
        outputs_by_decl.push(outputs);
        output_matched_by_decl.push(output_matched);
    }
    let virtual_importers = lookup
        .map(|lookup| {
            match_unresolved_output_importers(
                root,
                declarations,
                graph_files,
                lookup,
                &mut output_matched_by_decl,
            )
        })
        .unwrap_or_else(|| vec![Vec::new(); declarations.len()]);
    let mut edges = Vec::new();
    for (index, decl) in declarations.iter().enumerate() {
        let label = generated_decl_label(index, decl);
        warn_unmatched_patterns(
            &decl.outputs,
            &output_matched_by_decl[index],
            &label,
            "outputs",
        );
        let inputs = &inputs_by_decl[index];
        let mut emitted_sources = crate::fx::PathSet::default();
        for output in outputs_by_decl[index]
            .iter()
            .copied()
            .chain(virtual_importers[index].iter().copied())
        {
            if !emitted_sources.insert(output.to_path_buf()) {
                continue;
            }
            let output_node = NodeId::file_in(interner, output);
            for input in inputs {
                if output != *input {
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

fn generated_decl_label(
    index: usize,
    decl: &crate::config::v2::schema::GeneratedSourceConfig,
) -> String {
    decl.name.as_deref().map_or_else(
        || format!("generatedSources[{index}]"),
        |name| format!("generatedSources[{index}] ({name})"),
    )
}

// Track every matching pattern, including overlapping globs, while adding
// each file only once to the output × input product.
fn match_generated_patterns<'a>(
    candidates: &[(&'a Path, String)],
    patterns: &[String],
) -> (Vec<&'a Path>, Vec<bool>) {
    let mut matched = vec![false; patterns.len()];
    let Some(set) = crate::codebase::generated_sources::compile_globset(patterns) else {
        return (Vec::new(), matched);
    };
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
    (files, matched)
}

fn warn_unmatched_patterns(patterns: &[String], matched: &[bool], label: &str, field: &str) {
    for (index, pattern) in patterns.iter().enumerate() {
        if !matched[index] {
            eprintln!(
                "warning: {label}.{field}[{index}] pattern `{pattern}` matched no files. Check the path and Git ignore rules, or use `dir/**` for a directory."
            );
        }
    }
}

include!("edge_generated_sources_importers.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_generated_sources_tests.rs"]
mod edge_generated_sources_tests;
