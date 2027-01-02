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
    plan: GraphBuildPlan,
    interner: &PathInterner,
) -> ImportPass {
    let template_index = TemplatePathIndex::new(graph_files);
    let grouped = parsed_imports
        .par_iter()
        .map(|(path, facts, reachable)| {
            import_file_pass(
                (path, facts, reachable),
                plan,
                resolver,
                workspace,
                &template_index,
                interner,
            )
        })
        .collect::<Vec<_>>();
    let mut pass = ImportPass::default();
    for (FileImportPass { importer, edges, edge_roles, possible_edges, targets, template_prefixes }, (_, facts, _)) in grouped.into_iter().zip(parsed_imports)
    {
        let importer = interner.intern_path(importer);
        pass.edges.extend(edges);
        merge_edge_roles_map(&mut pass.edge_roles, edge_roles);
        if !targets.is_empty() {
            let entry = pass.targets.entry(Arc::clone(&importer)).or_default();
            // Computed imports have no target record. A resolved sibling must
            // never erase their file-level diagnostic.
            entry.literal_dynamic_imports = !facts.imports.iter()
                .any(|imp| imp.kind == ImportKind::Dynamic && imp.computed);
            entry.records.reserve(targets.len());
            for (specifier, kind, include_in_aggregate, target) in targets {
                entry.merge(interner.intern_str(specifier), kind, target, include_in_aggregate);
            }
        }
        if !possible_edges.is_empty() {
            pass.targets.entry(Arc::clone(&importer)).or_default().extras_mut().possible_edges = possible_edges;
        }
        if let Some(file) = pass.targets.get_mut(importer.as_ref()) {
            file.record_static_load(resolver, workspace, importer.as_ref());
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
            ImportTarget::File(file) => Some(file.to_path_buf()),
            _ => None,
        },
        |path, source| {
            let c = resolver.classify_import(source, path, workspace, files, ImportKind::Require);
            c.resolver_path().or_else(|| c.workspace_path())
                .filter(|target| files.visible_path(target).is_some())
                .map(Path::to_owned)
        },
    );
    for (path, target) in edges {
        for visible in files.visible_paths(&target) {
            let edge = (NodeId::file_in(interner, &path), NodeId::file_in(interner, visible), EdgeKind::Require);
            merge_edge_role(&mut pass.edge_roles, &edge.0, &edge.1, edge.2, ImportRoles::RUNTIME);
            pass.edges.push(edge);
        }
        let recorded = files.visible_path(&target).map(Path::to_owned).unwrap_or(target);
        pass.targets.entry(interner.intern_path(path)).or_default().extras_mut().injected.push(recorded);
    }
}
include!("edge_import_pass.rs");
include!("edge_injected_paths.rs");
include!("edge_import_pass_helpers.rs");
fn collect_asset_edges(
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    report_roles: bool,
    interner: &PathInterner,
) -> (Vec<Edge>, EdgeRoles) {
    parsed_imports.par_iter().fold(
        || (Vec::new(), fx_map()),
        |(mut edges, mut roles), (path, facts, reachable)| {
            for (index, imp, target) in module_references(facts).enumerate()
                .filter(|(_, imp)| import_is_reachable(imp, facts, reachable))
                .filter(|(_, imp)| !matches!(imp.kind, ImportKind::Type | ImportKind::RequireResolve))
                .filter(|(_, imp)| {
                    imp.specifier.starts_with('.')
                        || imp.specifier.starts_with('/')
                        || resolver.matches_paths_alias(&imp.specifier, path)
                })
                .flat_map(|(index, imp)| resolver.resolve(&imp.specifier, path).into_iter()
                    .flat_map(|raw| graph_files.visible_paths(&raw))
                    .filter(|target| !is_indexable(target))
                    .map(move |target| (index, imp, target)))
            {
                let edge = (
                    NodeId::file_in(interner, *path),
                    NodeId::file_in(interner, target),
                    EdgeKind::AssetImport,
                );
                if is_json_path(target)
                    && !crate::codebase::ts_resolver::is_stripped_query_or_fragment(&imp.specifier, target)
                {
                    if let Some(emit) = graph_files.role_emit_with(path, report_roles, Some(resolver)) {
                        let erased = facts.module_reference_is_erased(path, imp, index, &emit);
                        let role = json_import_roles(erased, emit.resolves_json() && facts.compiler_reference(path, imp.kind, index));
                        merge_edge_role(&mut roles, &edge.0, &edge.1, edge.2, role);
                    }
                }
                edges.push(edge);
            }
            (edges, roles)
        },
    ).reduce(
        || (Vec::new(), fx_map()),
        |(mut edges, mut roles), (other, additional)| {
            edges.extend(other);
            merge_edge_roles_map(&mut roles, additional);
            (edges, roles)
        },
    )
}

include!("edge_workspace.rs");
include!("edge_import_meta_glob.rs");
