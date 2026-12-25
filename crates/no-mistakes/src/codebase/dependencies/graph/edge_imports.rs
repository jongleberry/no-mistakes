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

struct FileImportPass {
    importer: PathBuf,
    edges: Vec<Edge>,
    targets: Vec<RecordedImportTarget>,
    template_prefixes: Vec<(String, TemplatePrefixTarget)>,
}

fn collect_import_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> ImportPass {
    let template_index = TemplatePathIndex::new(graph_files);
    let grouped = parsed_imports
        .par_iter()
        .map(|(path, facts, reachable)| {
            import_file_pass(
                path,
                facts,
                reachable,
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
        if !template_prefixes.is_empty() {
            let entry = &mut pass.targets.entry(importer).or_default().template_prefixes;
            for (prefix, target) in template_prefixes {
                record_template_prefix_target(entry, prefix, target);
            }
        }
    }
    project_injected_paths(&mut pass, parsed_imports, resolver, workspace, graph_files, interner);
    pass
}

include!("edge_import_template_prefix.rs");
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
    interner: &PathInterner,
) -> Vec<Edge> {
    if !workspace.has_resolvable_packages() {
        return vec![];
    }

    parsed_imports
        .par_iter()
        .flat_map_iter(|(path, facts, reachable)| {
            let mut edges = Vec::new();
            for extracted in module_references(facts) {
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
                    let Some(entry) = resolver
                        .classify_import(spec, path, workspace, graph_files, imp.kind)
                        .workspace_path()
                        .and_then(|entry| graph_files.visible_path(entry))
                    else {
                        return;
                    };
                    let kind = if imp.kind == ImportKind::Type {
                        EdgeKind::WorkspaceTypeImport
                    } else {
                        EdgeKind::WorkspaceImport
                    };
                    edges.push((
                        NodeId::file_in(interner, *path),
                        NodeId::file_in(interner, entry),
                        kind,
                    ));
                });
            }
            edges
        })
        .collect()
}
include!("edge_import_meta_glob.rs");
