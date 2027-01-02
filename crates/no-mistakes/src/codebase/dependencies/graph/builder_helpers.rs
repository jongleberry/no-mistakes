use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
fn graph_edge_sources(
    session: &AnalysisSession,
    edge_inputs: &GraphEdgeBuildInputs<'_>,
) -> Arc<SourceStore> {
    session
        .existing_sources_for(edge_inputs.root)
        .or_else(|| {
            edge_inputs
                .visible_paths
                .map(|snapshot| snapshot.source_store_for(edge_inputs.root))
        })
        .unwrap_or_else(|| {
            Arc::new(SourceStore::new_observed(
                Arc::new(crate::codebase::ts_source::FileInventory::from_paths(
                    edge_inputs.graph_files.all(),
                )),
                session.observer().cloned(),
            ))
        })
}
struct GraphEdgeBuildInputs<'a> {
    route_projection: Arc<RouteProjection>,
    root: &'a Path,
    tsconfig: &'a TsConfig,
    tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    plan: GraphBuildPlan,
    workspace: Option<&'a crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    graph_files: &'a GraphFiles,
    config_options: Option<&'a GraphConfigOptions>,
    playwright_settings: crate::codebase::playwright_hooks::PlaywrightGraphScope<'a>,
    config_path: Option<&'a Path>,
    dotnet_facts: Option<&'a crate::codebase::dotnet::DotnetFactMap>,
    swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
    swift_reverse_seeds: Option<&'a SwiftReverseSeeds>,
    import_resolution_cache: Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
    visible_paths: Option<&'a crate::codebase::ts_source::VisiblePathSnapshot>,
    workflow_documents: Option<crate::codebase::ci_workflows::PreparedWorkflowDocuments<'a>>,
    interner: Arc<PathInterner>,
}

include!("builder_snapshot_requirement.rs");

fn parsed_imports_for_plan<'a>(
    plan: GraphBuildPlan,
    config_options: Option<&GraphConfigOptions>,
    files: &'a [PathBuf],
    facts: Option<&'a dyn TsFactLookup>,
) -> Result<ParsedImports<'a>> {
    let has_generated_sources = plan.generated_sources
        && config_options.is_some_and(|options| !options.generated_sources.is_empty());
    if !(plan.imports || plan.resources || plan.workspace || plan.assets || has_generated_sources) {
        return Ok(Vec::new());
    }
    let Some(facts) = facts else {
        anyhow::bail!(
            "TS import facts are required when import, workspace, or asset edges are requested"
        );
    };
    Ok(collect_parsed_imports_from_facts(files, facts))
}

fn collect_http_process_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> (Vec<Edge>, Vec<Edge>) {
    let mut edges = Vec::new();
    let mut supplemental = Vec::new();
    if inputs.plan.http {
        let sources = graph_edge_sources(session, inputs);
        edges.extend(collect_http_call_edges_with_recall(
            inputs.root, facts, &[],
            inputs.graph_files.indexable(), inputs.graph_files.all(),
            inputs.config_options, &sources, &inputs.interner,
            inputs.plan.recall_route_matching,
        ));
        edges.extend(collect_lang_http_client_edges(inputs, facts, session, &mut supplemental));
    }
    if inputs.plan.process {
        edges.extend(collect_process_spawn_edges(
            inputs.root,
            facts,
            &[],
            inputs.graph_files,
            &inputs.interner,
        ));
    }
    (edges, supplemental)
}
fn collect_swift_edges_for_plan(
    inputs: &GraphEdgeBuildInputs<'_>,
    ts_facts: Option<&dyn TsFactLookup>,
    session: &crate::codebase::analysis_session::AnalysisSession,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<Edge> {
    if !inputs.plan.swift {
        return Vec::new();
    }
    collect_swift_edges_with_facts(
        SwiftEdgeInputs {
            route_projection: inputs.route_projection.clone(),
            root: inputs.root,
            tsconfig: inputs.tsconfig,
            tsconfig_catalog: inputs.tsconfig_catalog,
            all_files: inputs.graph_files.all(),
            resource_candidates: inputs.graph_files.resource_candidates(),
            include_resources: inputs.plan.resources,
            config_options: inputs.config_options,
            ts_facts,
            prepared_facts: inputs.swift_facts,
            sources: Some(sources),
            session,
            reverse_seeds: inputs.swift_reverse_seeds,
        },
        session.interner(),
    )
}

fn collect_dotnet_edges_for_plan(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &crate::codebase::ts_source::SourceStore,
) -> (Vec<Edge>, Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>) {
    if !inputs.plan.dotnet {
        return (Vec::new(), Vec::new());
    }
    collect_dotnet_edges_with_diagnostics(
        inputs.root, inputs.graph_files.all(),
        inputs.plan.resources.then_some(inputs.graph_files.resource_candidates()),
        inputs.config_options, inputs.dotnet_facts, Some(sources), &inputs.interner,
    )
}

fn merge_language_frontend_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    session: &crate::codebase::analysis_session::AnalysisSession,
    sources: &Arc<SourceStore>,
    forward: &mut EdgeMap,
    supplemental: &mut FxHashSet<Edge>,
) {
    let files = inputs.graph_files.all_shared();
    let edges = collect_language_frontend_edges(
        inputs.root, &files, inputs.config_options,
        sources,
        &inputs.interner,
        session,
        FrontendEdgeFlags {
            links: Some(inputs.graph_files),
            resources: inputs.graph_files.resource_candidates(),
            ts_facts: facts,
            correspondence: inputs.plan.correspondence_frontends,
            skip_rust: inputs.plan.rust_test_plan,
            symbols: inputs.plan.symbols,
        },
    );
    if let Some(options) = inputs.config_options.filter(|_| inputs.plan.correspondence_frontends && inputs.plan.tests) {
        let config = lang_config_from_options(options);
        let facts = session.lang_frontend_facts(inputs.root, &files, &config, sources);
        // A parsed reference alone cannot rule out dynamic PHP test users.
        supplemental.extend(edges.iter().filter(|edge| edge.2 == EdgeKind::PhpReference).cloned());
        for (language, import, reference) in [
            (&facts.java, EdgeKind::JavaImport, EdgeKind::JavaReference),
            (&facts.kotlin, EdgeKind::KotlinImport, EdgeKind::KotlinReference),
        ] {
            if language.files.is_empty() {
                continue;
            }
            supplemental.extend(edges.iter().filter(|edge| edge.2 == reference).cloned());
            let mut ordinary = Vec::new();
            emit_lang_edges(language, import, reference, &mut ordinary, &inputs.interner, None);
            for edge in ordinary {
                supplemental.remove(&edge);
            }
        }
    }
    merge_seeded_edges(forward, edges);
}

fn collect_terraform_edges_for_plan(inputs: &GraphEdgeBuildInputs<'_>, sources: &SourceStore) -> Vec<Edge> {
    if !inputs.plan.terraform {
        return Vec::new();
    }
    collect_terraform_edges(
        inputs.root,
        inputs.graph_files.all(),
        inputs.config_options, Some(sources), inputs.graph_files.linked_inputs.as_deref(),
        &inputs.interner,
    )
}

fn push_route_ref_edge(edges: &mut Vec<Edge>, source: &Path, target: &Path, interner: &PathInterner) {
    edges.push((NodeId::file_in(interner, source), NodeId::file_in(interner, target), EdgeKind::RouteRef));
}
