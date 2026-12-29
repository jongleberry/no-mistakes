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

struct SymbolFileEdgeInputs<'a> {
    path: &'a Path,
    facts: &'a dyn TsFactLookup,
    resolver: &'a dyn ImportResolution,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible_files: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    graph_files: &'a GraphFiles,
    http_route_defs: &'a [(PathBuf, String)],
    interner: &'a PathInterner,
}
