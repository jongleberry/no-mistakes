fn collect_parsed_imports_from_facts<'a>(
    files: &'a [PathBuf],
    facts: &'a dyn TsFactLookup,
) -> ParsedImports<'a> {
    files
        .par_iter()
        .filter_map(|path| {
            facts.get_ts_facts(path).map(|file_facts| {
                let reachable = reachable_function_scopes(file_facts);
                (path, file_facts, reachable)
            })
        })
        .collect()
}

fn collect_import_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    include_jsdoc: bool,
    interner: &PathInterner,
) -> ImportPass {
    let template_index = TemplatePathIndex::new(graph_files);
    let grouped = parsed_imports
        .par_iter()
        .map(|(path, facts, reachable)| {
            import_file_pass(
                (path, facts, reachable),
                include_jsdoc,
                resolver,
                workspace,
                &template_index,
                interner,
            )
        })
        .collect::<Vec<_>>();
    let mut pass = ImportPass::default();
    for FileImportPass {
        importer,
        edges,
        possible_edges,
        targets,
        template_prefixes,
    } in grouped
    {
        pass.edges.extend(edges);
        for (specifier, kind, include_in_aggregate, target) in targets {
            merge_import_target_for_kind(
                &mut pass.targets,
                &importer,
                specifier,
                kind,
                target,
                include_in_aggregate,
            );
        }
        if !possible_edges.is_empty() {
            pass.targets.entry(importer.clone()).or_default().possible_edges = possible_edges;
        }
        if let Some(file) = pass.targets.get_mut(&importer) {
            file.record_static_load(resolver, workspace, &importer);
        }
        record_file_template_prefixes(&mut pass.targets, importer, template_prefixes);
    }
    project_injected_paths(&mut pass, parsed_imports, resolver, workspace, graph_files, interner);
    pass
}
include!("edge_import_template_index.rs");
include!("edge_import_template_prefix.rs");
fn project_injected_paths(
    pass: &mut ImportPass,
    parsed: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    files: &GraphFiles,
    interner: &PathInterner,
) {
    let edges = injected_dependencies(
        parsed
            .iter()
            .map(|(path, facts, _)| (path.as_path(), *facts)),
        |path, source, kind| match pass.targets.get(path)?.get_for_kind(source, kind)? {
            ImportTarget::File(file) => Some(file.clone()),
            _ => None,
        },
        |path, source| {
            let classification =
                resolver.classify_import(source, path, workspace, files, ImportKind::Require);
            classification
                .resolver_path()
                .or_else(|| classification.workspace_path())
                .and_then(|target| files.visible_path(target))
                .map(Path::to_owned)
        },
    );
    for (path, target) in edges {
        pass.edges.push((
            NodeId::file_in(interner, &path),
            NodeId::file_in(interner, &target),
            EdgeKind::Require,
        ));
        pass.targets.entry(path).or_default().injected.push(target);
    }
}
include!("edge_import_pass.rs");
include!("edge_injected_paths.rs");
include!("edge_import_pass_helpers.rs");
fn collect_asset_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> Vec<Edge> {
    parsed_imports
        .par_iter()
        .flat_map_iter(|(path, facts, reachable)| {
            module_references(facts)
                .filter(|imp| import_is_reachable(imp, facts, reachable))
                .filter(|imp| !matches!(imp.kind, ImportKind::Type | ImportKind::RequireResolve))
                .filter(|imp| {
                    imp.specifier.starts_with('.')
                        || imp.specifier.starts_with('/')
                        || resolver.matches_paths_alias(&imp.specifier, path)
                })
                .filter_map(|imp| {
                    resolver.resolve(&imp.specifier, path).and_then(|target| {
                        let target = graph_files.visible_path(&target)?;
                        if is_indexable(target) {
                            return None;
                        }
                        Some((
                            NodeId::file_in(interner, *path),
                            NodeId::file_in(interner, target),
                            EdgeKind::AssetImport,
                        ))
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn collect_workspace_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    retain_runtime: bool,
    include_jsdoc: bool,
    interner: &PathInterner,
) -> Vec<Edge> {
    if !workspace.has_resolvable_packages() {
        return vec![];
    }
    parsed_imports
        .par_iter()
        .flat_map_iter(|(path, facts, reachable)| {
            let mut edges = Vec::new();
            for extracted in graph_module_references(facts, include_jsdoc) {
                for_each_import_operation(extracted, |imp| {
                    if matches!(
                        graph_edge_kind_for_extracted_import(imp, facts, reachable),
                        None | Some(EdgeKind::ConditionalRequire)
                    ) || imp.kind == ImportKind::RequireResolve
                    {
                        return;
                    }
                    let spec = &imp.specifier;
                    if spec.starts_with('.') {
                        return;
                    }
                    let found =
                        resolver.classify_import(spec, path, workspace, graph_files, imp.kind);
                    let entries = workspace_edge_targets(&found, resolver, imp, path, retain_runtime, |local| {
                        !retain_runtime && graph_files.visible_path(local).is_some()
                    });
                    let kind = if imp.kind == ImportKind::Type {
                        EdgeKind::WorkspaceTypeImport
                    } else {
                        EdgeKind::WorkspaceImport
                    };
                    for entry in entries.into_iter().flatten().filter_map(|p| graph_files.visible_path(p)) {
                        edges.push((
                            NodeId::file_in(interner, *path),
                            NodeId::file_in(interner, entry),
                            kind,
                        ));
                    }
                });
            }
            edges
        })
        .collect()
}
include!("edge_import_meta_glob.rs");
