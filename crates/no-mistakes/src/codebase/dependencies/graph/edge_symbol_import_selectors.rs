include!("edge_symbol_import_selectors_unknown.rs");
include!("selector_requires.rs");

#[derive(Default)]
struct ExportedSymbols {
    runtime: FxHashSet<NodeId>,
    type_only: FxHashSet<NodeId>,
}

impl ExportedSymbols {
    fn from_edges<'a>(edges: impl Iterator<Item = &'a Edge>) -> Self {
        let mut exported = Self::default();
        for (from, to, kind) in edges {
            if !matches!(from, NodeId::File(_)) {
                continue;
            }
            match star_edge_namespace(kind).unwrap_or(StarExportNamespace::Type) {
                StarExportNamespace::Value => {
                    exported.runtime.insert(to.clone());
                }
                StarExportNamespace::Type => {
                    exported.type_only.insert(to.clone());
                }
            }
        }
        exported
    }

    fn contains(&self, symbol: &NodeId, type_only: bool) -> bool {
        self.runtime.contains(symbol) || (type_only && self.type_only.contains(symbol))
    }
}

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
    let export_results: Vec<_> = input
        .graph_files
        .indexable()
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
            collect_export_edges_with_provenance(
                inputs,
                &mut Vec::new(),
                &mut HashMap::new(),
                &mut edges,
                Some(&mut provenance),
            );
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
    let chunks: Vec<_> = input
        .graph_files
        .indexable()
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
            Some(collect_symbol_import_selectors_file(
                inputs,
                file_facts,
                export_edges
                    .get(path)
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                &exported,
                input.plan.imports,
            ))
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
    load: WorkspaceLoadKind,
) -> Option<PathBuf> {
    let kind = match load {
        WorkspaceLoadKind::Import => {
            crate::codebase::dependencies::extract::ImportKind::Static
        }
        WorkspaceLoadKind::Require => {
            crate::codebase::dependencies::extract::ImportKind::Require
        }
        WorkspaceLoadKind::Type => crate::codebase::dependencies::extract::ImportKind::Type,
    };
    let classification =
        inputs
            .resolver
            .classify_import(
                source,
                inputs.path,
                inputs.workspace,
                inputs.graph_files,
                kind,
            );
    // A visible resolver path wins. Otherwise use the prepared workspace
    // source, unless a tsconfig paths pattern owns the specifier.
    if let Some(path) = visible_selector_path(inputs, classification.resolver_path()) {
        return Some(path);
    }
    let workspace = visible_selector_path(inputs, classification.workspace_path());
    if workspace.is_some()
        && classification.resolver_path().is_none()
        && paths_alias_owns(inputs, source)
    {
        return None;
    }
    workspace
}

fn selector_load_kind(is_type_only: bool) -> WorkspaceLoadKind {
    if is_type_only {
        WorkspaceLoadKind::Type
    } else {
        WorkspaceLoadKind::Import
    }
}

fn workspace_import_target(
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    path: &Path,
    visible_files: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    import: &crate::codebase::ts_symbols::NamedImport,
) -> Option<PathBuf> {
    resolver.workspace_target(workspace,
        &import.source,
        path,
        visible_files,
        WorkspaceLoadKind::from(import.import_kind()),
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
