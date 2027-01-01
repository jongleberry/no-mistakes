mod symbol_projections;

#[derive(Default)]
struct SymbolEdgeEvidence {
    members: NamespaceMembers,
    bare_imports: FxHashSet<Edge>,
}

fn collect_symbol_edges(
    root: &Path,
    graph_files: SymbolGraphFiles<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
) -> (Vec<Edge>, SymbolEdgeEvidence) {
    let SymbolGraphFiles {
        indexable: files,
        all: all_files,
        visible: visible_files,
        graph_files,
        jsdoc_imports,
    } = graph_files;
    let http_route_defs = collect_symbol_http_route_defs(root, all_files, facts, config_options);
    let by_file: Vec<_> = files
        .par_iter()
        .map(|path| {
            let mut edges = Vec::new();
            let mut members = fx_map();
            let mut bare = Vec::new();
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
                }, &mut bare);
                edges.extend(found);
                members.extend(uses);
            });
            (edges, members, bare)
        })
        .collect();
    let mut evidence = SymbolEdgeEvidence::default();
    let mut edges = Vec::with_capacity(by_file.iter().map(|(edges, _, _)| edges.len()).sum());
    for (found, uses, bare) in by_file {
        // All projections of this importer have contributed. An independent
        // read of the same target takes precedence over initialization.
        if !bare.is_empty() {
            evidence.bare_imports.extend(bare.iter().cloned());
            for edge in &found {
                evidence.bare_imports.remove(edge);
            }
            edges.extend(bare);
        }
        edges.extend(found);
        evidence.members.extend(uses);
    }
    (edges, evidence)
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
        // Whole namespaces use the same finalized exports as TS import types.
        if jsdoc.imported == "*" && jsdoc.members.is_none() {
            continue;
        }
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
        }
    }
}
