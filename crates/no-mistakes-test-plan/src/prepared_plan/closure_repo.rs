use super::{closure::PreparedGraph, GraphBuildPlan, PreparedTestPlanRequest};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_precollected_graph_facts_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::dependencies::config_use::split_by_config_use;
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, GraphFiles, PreparedGraphBuild, TsFactLookup,
};
use no_mistakes_core::codebase::dotnet::DotnetFactMap;
use no_mistakes_core::codebase::ts_resolver::ImportResolutionCache;
use no_mistakes_core::codebase::ts_source::facts::{
    collect_ts_facts_with_context_and_sources, TsFactContext, TsFactPlan,
};
use no_mistakes_core::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes_core::fx::PathSet;
use std::path::PathBuf;
use std::sync::Arc;
pub(super) struct ScopedFacts {
    pub(super) graph_files: GraphFiles,
    pub(super) visible_paths: Option<VisiblePathSnapshot>,
    pub(super) facts: Box<dyn TsFactLookup>,
}

pub(super) fn config_independent_files(
    graph_files: &GraphFiles,
    facts: &dyn TsFactLookup,
    plan: TsFactPlan,
) -> PathSet {
    let files = graph_files.indexable().iter().map(PathBuf::as_path);
    let split = split_by_config_use(files, Some(facts), plan, graph_files);
    split.independent.into_iter().map(PathBuf::from).collect()
}

pub(super) fn build_repository_graph(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: TsFactContext,
    graph_files: GraphFiles,
) -> Result<PreparedGraph, String> {
    let graph_visible_paths = request
        .visible_paths
        .with_request_paths(&request.root, graph_files.all());
    let playwright = request.planning_playwright_facts(&graph_visible_paths)?;
    let (graph_plan, playwright) = request.graph_playwright_demand(playwright, &graph_files);
    let facts: Box<dyn TsFactLookup> =
        no_mistakes_core::perf_trace::trace("tests_plan.facts", || {
            if let Some(playwright) = playwright {
                Box::new(
                    collect_check_facts_with_precollected_graph_facts_and_sources(
                        &request.root,
                        graph_files.iter_visible().cloned().collect(),
                        CheckFactPlan {
                            graph: fact_plan,
                            graph_context: fact_context,
                            ..Default::default()
                        },
                        playwright,
                        request.prepared_test_projects.graph_facts().clone(),
                        request
                            .prepared_test_projects
                            .graph_route_occurrences()
                            .clone(),
                        Arc::clone(&request.sources),
                    ),
                )
            } else {
                let mut facts = request.prepared_test_projects.graph_facts().clone();
                let remaining: Vec<PathBuf> = graph_files
                    .indexable()
                    .iter()
                    .filter(|path| !facts.contains_key(path))
                    .cloned()
                    .collect();
                facts.extend(collect_ts_facts_with_context_and_sources(
                    &remaining,
                    fact_plan,
                    &fact_context,
                    &request.sources,
                ));
                Box::new(facts) as Box<dyn TsFactLookup>
            }
        });
    let skipped_warning = super::skipped::warning(
        request,
        fact_plan,
        &graph_files,
        &graph_files,
        facts.as_ref(),
    );
    let graph = build_dep_graph(
        request,
        graph_plan,
        &graph_files,
        &graph_visible_paths,
        facts.as_ref(),
        request.package_manifest_analysis.directory_cache.as_deref(),
    )?;
    Ok(PreparedGraph {
        json_assets: request
            .json_assets
            .select(&request.root, &graph, &graph_files),
        graph,
        config_independent: config_independent_files(&graph_files, facts.as_ref(), fact_plan),
        graph_files,
        inventory: request.seed_inventory.inventory.clone(),
        skipped_warning,
        server_route_closures: Default::default(),
    })
}

pub(super) fn build_final_graph_files(
    request: &PreparedTestPlanRequest,
    files: Vec<PathBuf>,
) -> GraphFiles {
    super::closure_edges::build_final_graph_files_excluding(request, files, &[])
}

pub(super) fn build_dep_graph(
    request: &PreparedTestPlanRequest,
    mut plan: GraphBuildPlan,
    graph_files: &GraphFiles,
    graph_visible_paths: &VisiblePathSnapshot,
    facts: &dyn TsFactLookup,
    import_resolution_cache: Option<&ImportResolutionCache>,
) -> Result<DepGraph, String> {
    no_mistakes_core::perf_trace::trace("tests_plan.graph_build", || {
        let (swift_seeds, scan_facts) =
            super::swift_graph_scope::swift_only_seeds(request, graph_files);
        let session = AnalysisSession::new(no_mistakes_core::diagnostics::current());
        let fixture_seeds = super::rust_fixture_seeds::rust_fixture_seeds(request);
        let mut graph = {
            let no_dotnet = DotnetFactMap::default();
            let mut dotnet_facts = request.prepared_test_projects.dotnet_facts();
            if swift_seeds.is_some() {
                plan.dotnet = false;
                // HTTP and route edges would otherwise collect .NET facts again.
                dotnet_facts = Some(&no_dotnet);
            } else if let Some(scan_facts) = scan_facts.as_deref() {
                // The route scan already extracted these facts; reusing them
                // saves a second extraction in the whole-graph build.
                dotnet_facts = Some(scan_facts);
            }
            DepGraph::build_with_plan_files_prepared_config_and_all_facts(
                PreparedGraphBuild {
                    root: &request.root,
                    tsconfig: &request.tsconfig,
                    tsconfig_catalog: Some(&request.tsconfig_catalog),
                    plan,
                    graph_files,
                    config_path: request.args.config.as_deref(),
                    prepared: &request.prepared_graph_config,
                    facts: Some(facts),
                    import_resolution_cache,
                    dotnet_facts,
                    swift_facts: request.prepared_test_projects.swift_facts(),
                    swift_reverse_seeds: swift_seeds.as_ref(),
                    visible_paths: Some(graph_visible_paths),
                },
                Arc::clone(&session),
                fixture_seeds.is_some(),
            )
            .map_err(|error| format!("{error:#}"))?
        };
        let changed = request.changed_files.iter();
        let inputs = changed.chain(&request.collected.deleted);
        let files = graph_files.iter_visible().chain(inputs);
        graph.link_unreadable_launches(files.map(PathBuf::as_path));
        graph.link_name_gaps();
        graph.link_route_gaps();
        graph.link_possible_type_readers();
        let mut graph = graph.with_vitest_setup_projects(
            request
                .prepared_test_projects
                .plan_setup_projects(Some(request.prepared_graph_config.workspace())),
        );
        if !request.args.direct_test_owner
            && request.args.framework == Some(no_mistakes_core::tests::TestFramework::Playwright)
        {
            graph.project_storage_by_target();
        }
        // Reachability must see both gap links and the final lazy setup overlay.
        if let Some(seeds) = fixture_seeds {
            super::rust_fixture_seeds::materialize(
                seeds,
                request,
                graph_files,
                &mut graph,
                session.interner(),
            );
        }
        // A Rust resource reader rules out a default-import-only JSON module.
        if request.graph_plan.vitest_barrel_runtime
            && request.prepared_test_projects.plain_vitest_json
        {
            graph.classify_json_data(&request.changed_files, &request.sources, facts);
        }
        if request.graph_plan.barrel_reexport_selectors {
            request.retain_removed_initializers(&mut graph, graph_files, facts);
        }
        request.package_manifest_analysis.clear_resolutions();
        Ok(graph)
    })
}
