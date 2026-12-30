mod symbol_projections;

fn collect_symbol_edges(
    root: &Path,
    graph_files: SymbolGraphFiles<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
) -> (Vec<Edge>, NamespaceMembers) {
    let SymbolGraphFiles {
        indexable: files,
        all: all_files,
        visible: visible_files,
        graph_files,
        jsdoc_imports,
    } = graph_files;
    let http_route_defs = collect_symbol_http_route_defs(root, all_files, facts, config_options);
    let (by_file, members): (Vec<Vec<Edge>>, Vec<NamespaceMembers>) = files
        .par_iter()
        .map(|path| {
            let mut edges = Vec::new();
            let mut members = fx_map();
            symbol_projections::for_symbol_projections(resolver, |resolver| {
                let (found, uses) = collect_symbol_edges_for_file(SymbolFileEdgeInputs {
                    path,
                    facts,
                    resolver,
                    workspace,
                    visible_files,
                    graph_files,
                    http_route_defs: &http_route_defs,
                    jsdoc_imports,
                    interner,
                });
                edges.extend(found);
                members.extend(uses);
            });
            (edges, members)
        })
        .unzip();
    let mut edges = Vec::with_capacity(by_file.iter().map(Vec::len).sum());
    edges.extend(by_file.into_iter().flatten());
    (edges, members.into_iter().flatten().collect())
}

#[derive(Clone, Copy)]
struct SymbolFileEdgeInputs<'a> {
    path: &'a Path,
    facts: &'a dyn TsFactLookup,
    resolver: &'a dyn ImportResolution,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible_files: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    graph_files: &'a GraphFiles,
    http_route_defs: &'a [(PathBuf, String)],
    jsdoc_imports: bool,
    interner: &'a PathInterner,
}

fn push_jsdoc_symbol_edges(
    reader: &NodeId,
    input: &SymbolFileEdgeInputs<'_>,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    edges: &mut Vec<Edge>,
) {
    if !input.jsdoc_imports {
        return;
    }
    for jsdoc in &file_facts.jsdoc.symbol_imports {
        let found = input.resolver.classify_import(
            &jsdoc.source,
            input.path,
            input.workspace,
            input.visible_files,
            ImportKind::Type,
        );
        let Some(target) = found
            .typescript_preferred_path()
            .or_else(|| found.workspace_path())
            .and_then(|file| input.graph_files.visible_path(file))
            .filter(|file| is_indexable(file))
        else {
            continue;
        };
        let kind = if found.typescript_workspace_checked() {
            EdgeKind::WorkspaceTypeImport
        } else {
            EdgeKind::TypeImport
        };
        if jsdoc.imported != "*" {
            edges.push((
                reader.clone(),
                NodeId::symbol_in(input.interner, target, &jsdoc.imported),
                kind,
            ));
        } else if let Some(members) = &jsdoc.members {
            for member in members {
                edges.push((
                    reader.clone(),
                    NodeId::symbol_in(input.interner, target, member),
                    kind,
                ));
            }
        } else if let Some(target_symbols) = input
            .facts
            .get_ts_facts(target)
            .and_then(|f| f.symbols.as_ref())
        {
            for export in &target_symbols.exports {
                if export.name != "*" {
                    edges.push((
                        reader.clone(),
                        NodeId::symbol_in(input.interner, target, export_symbol_name(export)),
                        kind,
                    ));
                }
            }
        }
    }
}
