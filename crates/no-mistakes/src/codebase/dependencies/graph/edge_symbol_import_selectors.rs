include!("edge_symbol_import_selectors_unknown.rs");
include!("selector_requires.rs");
include!("selector_glob_loads.rs");

include!("selector_exported_symbols.rs");

/// A syntactic selector projection for policies that count declared imports,
/// including unused ones. It shares the canonical graph, facts, and resolver,
/// while remaining distinct from legacy symbol execution reachability.
fn collect_symbol_import_selectors(
    input: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> (Vec<Edge>, SelectorImportSites) {
    let sources = graph_edge_sources(session, input);
    let external =
        ExternalStarProjection::new(input, facts, resolver, workspace, session, &sources);
    let source_files = input.graph_files.import_sources(Some(facts));
    let export_results: Vec<_> = source_files
        .par_iter()
        .filter_map(|path| {
            let file_facts = facts.get_ts_facts(path)?;
            let symbols = file_facts.symbols.as_ref()?;
            let inputs = ExportEdgeInputs {
                path,
                symbols,
                facts,
                resolver,
                workspace,
                visible_files: input.graph_files,
                graph_files: input.graph_files,
                interner: &input.interner,
            };
            let mut edges = Vec::new();
            let mut provenance = StarReexportProvenance::default();
            symbol_projections::for_symbol_projections(resolver, |resolver| {
                collect_export_edges_with_provenance(
                    ExportEdgeInputs { resolver, ..inputs },
                    &mut Vec::new(),
                    &mut HashMap::new(),
                    &mut edges,
                    Some(&mut provenance),
                );
            });
            external.extend_edges(path, &mut edges);
            Some((path.clone(), edges, provenance))
        })
        .collect();
    let mut export_edges = fx_map();
    let mut sites = selector_sites_with_pure_barrels(input, facts);
    for (path, file_export_edges, provenance) in export_results {
        sites.extend_star_provenance(provenance);
        export_edges.insert(path, file_export_edges);
    }
    let exported = ExportedSymbols::from_edges(export_edges.values().flatten());
    let chunks: Vec<_> = source_files
        .par_iter()
        .filter_map(|path| {
            let file_facts = facts.get_ts_facts(path)?;
            let symbols = file_facts.symbols.as_ref()?;
            let inputs = ExportEdgeInputs {
                path,
                symbols,
                facts,
                resolver,
                workspace,
                visible_files: input.graph_files,
                graph_files: input.graph_files,
                interner: &input.interner,
            };
            let mut edges = Vec::new();
            let mut sites = SelectorImportSites::default();
            symbol_projections::for_symbol_projections(resolver, |resolver| {
                let (found, projected) = collect_symbol_import_selectors_file(
                    ExportEdgeInputs { resolver, ..inputs },
                    file_facts,
                    export_edges
                        .get(path)
                        .map(Vec::as_slice)
                        .unwrap_or_default(),
                    &exported,
                    input.plan.imports,
                );
                edges.extend(found);
                sites.extend(projected);
            });
            let loads = &mut sites.glob_loads;
            collect_glob_selectors(input, path, file_facts, &exported, &mut edges, loads);
            Some((edges, sites))
        })
        .collect();
    let mut edges = Vec::new();
    for (file_edges, file_sites) in chunks {
        edges.extend(file_edges);
        sites.extend(file_sites);
    }
    edges.extend(export_edges.into_values().flatten().filter(|(_, _, kind)| {
        matches!(
            kind,
            EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport
        )
    }));
    (edges, sites)
}

fn selector_target(
    inputs: &ExportEdgeInputs<'_>,
    source: &str,
    kind: ImportKind,
) -> Option<PathBuf> {
    let classification = inputs.resolver.classify_import(
        source,
        inputs.path,
        inputs.workspace,
        inputs.graph_files,
        kind,
    );
    // A paths mapping owns both projections, including a failed mapping.
    if classification.bare_resolver_missed() && paths_alias_owns(inputs, source) {
        return None;
    }
    if let Some(path) = visible_selector_path(inputs, classification.resolver_path()) {
        return Some(path);
    }
    if classification.typescript_workspace_checked() {
        return None;
    }
    visible_selector_path(inputs, classification.workspace_path())
}

fn selector_load_kind(is_type_only: bool) -> ImportKind {
    if is_type_only {
        ImportKind::Type
    } else {
        ImportKind::Static
    }
}

/// Keep the original syntax until the importer determines the emitted load.
fn symbol_workspace_target(
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    source: &str,
    path: &Path,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    kind: ImportKind,
) -> Option<PathBuf> {
    let classification = resolver.classify_import(source, path, workspace, visible, kind);
    if classification.typescript_workspace_checked() {
        return classification.resolver_path().map(Path::to_path_buf);
    }
    classification.workspace_path().map(Path::to_path_buf)
}

fn workspace_import_target(
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    path: &Path,
    visible_files: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    import: &crate::codebase::ts_symbols::NamedImport,
) -> Option<PathBuf> {
    symbol_workspace_target(
        resolver,
        workspace,
        &import.source,
        path,
        visible_files,
        import.import_kind(),
    )
}

fn visible_selector_path(inputs: &ExportEdgeInputs<'_>, path: Option<&Path>) -> Option<PathBuf> {
    path.and_then(|path| inputs.graph_files.visible_path(path))
        .map(Path::to_path_buf)
}

/// A tsconfig `paths` pattern owns the specifier. A `baseUrl` join does not,
/// even when a candidate path happens to contain the specifier text.
fn paths_alias_owns(inputs: &ExportEdgeInputs<'_>, source: &str) -> bool {
    if source.starts_with(['.', '/', '#']) {
        return false;
    }
    inputs.resolver.matches_paths_alias(source, inputs.path)
}
