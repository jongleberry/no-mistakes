fn collect_symbol_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> (Vec<Edge>, SelectorImportSites) {
    let mut selectors = if edge_inputs.plan.symbol_import_selectors {
        collect_symbol_import_selectors(
            edge_inputs,
            facts.expect("symbol selector plan requires facts"),
            resolver,
            workspace,
            session,
        )
    } else {
        (Vec::new(), SelectorImportSites::default())
    };
    if !edge_inputs.plan.symbols {
        return selectors;
    }
    let facts = facts.expect("symbol plan requires TS facts");
    let graph_files = edge_inputs.graph_files;
    let interner = &edge_inputs.interner;
    let source_files = graph_files.import_sources(Some(facts));
    let (edges, evidence) = collect_symbol_edges(
        edge_inputs.root,
        SymbolGraphFiles {
            indexable: source_files.as_ref(),
            all: graph_files.all(),
            visible: graph_files,
            graph_files,
            jsdoc_imports: edge_inputs.plan.jsdoc_imports,
        },
        facts,
        resolver,
        workspace,
        edge_inputs.config_options,
        interner,
    );
    symbol_projections::for_symbol_projections(resolver, |projection| {
        let reads = collect_module_read_edges(
            source_files.as_ref(),
            &edges,
            &evidence.members,
            facts,
            edge_inputs.plan.jsdoc_imports,
            |specifier, kind, path| {
                import_target_with_graph_files(
                    specifier,
                    kind,
                    path,
                    projection,
                    workspace,
                    graph_files,
                    interner,
                )
            },
        );
        selectors.1.module_read_edges.extend(reads);
    });
    selectors.1.bare_import_edges = evidence.bare_imports;
    selectors.0.extend(edges);
    selectors
        .0
        .extend(selectors.1.module_read_edges.iter().cloned());
    selectors
}

type ManualMockLoads = Vec<(String, ImportKind)>;

struct ManualWarning {
    line: u32,
    // None means the path itself is dynamic or unresolved.
    targets: Option<Vec<PathBuf>>,
    uncertain_runner: bool,
}

#[derive(Default)]
struct TestEdgePass {
    edges: Vec<Edge>,
    manual_mocks: Vec<(PathBuf, ManualMockLoads, Vec<ManualWarning>)>,
}

fn collect_test_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &WorkspaceFallbackResolver<'_>,
) -> TestEdgePass {
    let mut pass = TestEdgePass::default();
    if edge_inputs.plan.tests {
        pass.edges = collect_test_edges(
            edge_inputs.root,
            edge_inputs.graph_files.indexable(),
            edge_inputs
                .config_options
                .and_then(|options| options.test_filter.as_ref()),
            &edge_inputs.interner,
        );
    }
    if let Some(facts) = facts.filter(|_| edge_inputs.plan.resources) {
        collect_manual_mocks(edge_inputs, facts, resolver, &mut pass);
    }
    pass
}

mod graphql;
pub(crate) use graphql::is_graphql_document;
mod nested_assets;
mod sass;
mod config_inputs;

fn expand_nested_assets(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    resolution: &EdgeResolutionContext<'_>,
    parsed_imports: &ParsedImports<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    core: &mut CoreIndependentEdges,
    diagnostics: &mut GraphFactDiagnostics,
) {
    config_inputs::expand(edge_inputs, resolution.sources, workspace, &mut core.assets, diagnostics);
    sass::expand(edge_inputs, resolution.sources, &mut core.assets, diagnostics);
    graphql::expand(
        edge_inputs,
        resolution.sources,
        resolution.resolver,
        parsed_imports,
        workspace,
        core,
        diagnostics,
    );
}

fn collect_asset_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
) -> (Vec<Edge>, EdgeRoles) {
    if !edge_inputs.plan.assets {
        return Default::default();
    }
    let (mut edges, roles) = collect_asset_edges(
        parsed_imports,
        resolver,
        edge_inputs.graph_files,
        edge_inputs.plan.import_roles,
        &edge_inputs.interner,
    );
    for (path, facts, _) in parsed_imports {
        for (_, asset) in edge_inputs
            .graph_files
            .angular_resource_targets(path, &facts.angular_resources)
        {
            if let Some(asset) = asset {
                edges.push((
                    NodeId::file_in(&edge_inputs.interner, *path),
                    NodeId::file_in(&edge_inputs.interner, asset),
                    EdgeKind::AssetImport,
                ));
            }
        }
    }
    (edges, roles)
}

fn collect_package_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> Vec<Edge> {
    if !edge_inputs.plan.package {
        return Vec::new();
    }
    (crate::codebase::package_analysis::hooks().manifest_edges)(
        edge_inputs.graph_files.all(),
        workspace,
        edge_inputs.graph_files,
        &edge_inputs.interner,
    )
}
