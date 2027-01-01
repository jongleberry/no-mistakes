fn collect_dotnet_file_reference_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let visibility = DotnetEdgeVisibility::new(facts);
    collect_dotnet_using_edges_with_visibility(facts, edges, interner, &visibility);
    collect_dotnet_reference_edges_with_visibility(facts, edges, interner, &visibility);
}

fn collect_dotnet_using_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let visibility = DotnetEdgeVisibility::new(facts);
    collect_dotnet_using_edges_with_visibility(facts, edges, interner, &visibility);
}

fn collect_dotnet_using_edges_with_visibility(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    visibility: &DotnetEdgeVisibility<'_>,
) {
    let mut project_globals: HashMap<&Path, std::collections::BTreeSet<&str>> = HashMap::new();
    for (project_path, project) in &facts.projects {
        let entry = project_globals.entry(project_path.as_path()).or_default();
        entry.extend(project.usings.iter().map(String::as_str));
        if let Some(files) = facts.files_by_project.get(project_path) {
            for file in files.iter().filter_map(|p| facts.files.get(p)) {
                entry.extend(file.global_usings.iter().map(String::as_str));
            }
        }
    }
    let mut target_cache: FxHashMap<(usize, &str), Vec<(&Path, NodeId)>> = fx_map();
    for file in facts.files.values() {
        let scope = visibility.scope(file);
        let mut usings: std::collections::BTreeSet<&str> =
            file.usings.iter().map(String::as_str).collect();
        for project in file.project.iter().chain(&file.uncertain_resolution_projects) {
            if let Some(globals) = project_globals.get(project.as_path()) {
                usings.extend(globals.iter().copied());
            }
        }
        if usings.is_empty() {
            continue;
        }
        let source_node = NodeId::file_in(interner, &file.path);
        for using in usings {
            if let Some(target_files) = facts.files_by_namespace.get(using) {
                let targets = target_cache.entry((scope, using)).or_insert_with(|| {
                    visibility
                        .scoped_targets(scope, target_files)
                        .into_iter()
                        .map(|path| (path.as_path(), NodeId::file_in(interner, path)))
                        .collect()
                });
                push_dotnet_node_edges(edges, &file.path, &source_node, targets, EdgeKind::DotnetUsing);
            }
        }
    }
}

fn collect_dotnet_reference_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let visibility = DotnetEdgeVisibility::new(facts);
    collect_dotnet_reference_edges_with_visibility(facts, edges, interner, &visibility);
}

fn collect_dotnet_reference_edges_with_visibility(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    visibility: &DotnetEdgeVisibility<'_>,
) {
    let mut target_cache: FxHashMap<(usize, &str), Vec<(&Path, NodeId)>> = fx_map();
    for file in facts.files.values() {
        if file.references.is_empty() {
            continue;
        }
        let scope = visibility.scope(file);
        let source_node = NodeId::file_in(interner, &file.path);
        for reference in &file.references {
            if let Some(target_files) = facts.declarations.get(reference) {
                let targets = target_cache
                    .entry((scope, reference.as_str()))
                    .or_insert_with(|| {
                        visibility
                            .scoped_targets(scope, target_files)
                            .into_iter()
                            .map(|path| (path.as_path(), NodeId::file_in(interner, path)))
                            .collect()
                    });
                push_dotnet_node_edges(
                    edges,
                    &file.path,
                    &source_node,
                    targets,
                    EdgeKind::DotnetReference,
                );
            }
        }
    }
}

fn push_dotnet_node_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    source_node: &NodeId,
    target_files: &[(&Path, NodeId)],
    kind: EdgeKind,
) {
    for (target, target_node) in target_files {
        if *target != source {
            edges.push((source_node.clone(), target_node.clone(), kind));
        }
    }
}
