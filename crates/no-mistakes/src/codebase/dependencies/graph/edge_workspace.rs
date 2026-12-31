fn collect_workspace_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    plan: GraphBuildPlan,
    interner: &PathInterner,
) -> (Vec<Edge>, EdgeRoles) {
    if !workspace.has_resolvable_packages() {
        return (vec![], fx_map());
    }
    let collected: Vec<(Vec<Edge>, EdgeRoles)> = parsed_imports
        .par_iter()
        .map(|(path, facts, reachable)| {
            let mut emit = None;
            let mut edges = Vec::new();
            let mut roles = fx_map();
            for (index, extracted) in graph_module_references(facts, plan.jsdoc_imports).enumerate() {
                for_each_import_operation(extracted, |imp| {
                    if matches!(
                        graph_edge_kind_for_extracted_import(imp, facts, reachable),
                        None | Some(EdgeKind::ConditionalRequire)
                    ) || imp.kind == ImportKind::RequireResolve
                        || imp.specifier.starts_with('.')
                    {
                        return;
                    }
                    let spec = &imp.specifier;
                    let found =
                        resolver.classify_import(spec, path, workspace, graph_files, imp.kind);
                    let entries =
                        workspace_edge_targets(&found, resolver, workspace, imp, path, plan.runtime_workspace_entries, |l| {
                            !plan.runtime_workspace_entries && graph_files.visible_path(l).is_some()
                        });
                    let kind = if imp.kind == ImportKind::Type {
                        EdgeKind::WorkspaceTypeImport
                    } else {
                        EdgeKind::WorkspaceImport
                    };
                    for entry in entries
                        .into_iter()
                        .flatten()
                        .flat_map(|p| graph_files.visible_paths(p))
                    {
                        let edge = (
                            NodeId::file_in(interner, *path),
                            NodeId::file_in(interner, entry),
                            kind,
                        );
                        let emit = emit.get_or_insert_with(|| graph_files.role_emit_with(path, plan.import_roles, Some(resolver)));
                        append_import_edge(
                            (&mut edges, &mut roles),
                            edge,
                            ImportRoleContext::new(path, imp, workspace, facts, index, emit.as_ref()),
                            &found,
                            graph_files,
                            interner,
                        );
                        // A directory link affects selection. Only the physical
                        // entry above is a compiler or runtime target.
                        for link in workspace.linked_package_links_for_target(entry) {
                            edges.push((
                                NodeId::file_in(interner, *path),
                                NodeId::file_in(interner, link),
                                kind,
                            ));
                        }
                    }
                });
            }
            (edges, roles)
        })
        .collect();
    let (mut all_edges, mut all_roles) = (Vec::new(), fx_map());
    for (edges, roles) in collected {
        all_edges.extend(edges);
        merge_edge_roles_map(&mut all_roles, roles);
    }
    (all_edges, all_roles)
}
