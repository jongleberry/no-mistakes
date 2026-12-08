// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::closure_edges::{advance_frontier, frontier_facts_complete, initial_frontier};
use super::closure_playwright::collect_playwright_closure;
use super::closure_repo::{build_dep_graph, build_final_graph_files, build_repository_graph};
use super::PreparedTestPlanRequest;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan_with_prepared, DepGraph, GraphFiles, TsFactLookup,
};
use crate::codebase::ts_resolver::{ImportResolutionCache, ScopedImportResolver};
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_context_and_sources, TsFactContext, TsFactPlan,
};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::fx::{fx_map, FxHashMap, PathSet};
use crate::tests::PlanInventory;
use std::path::PathBuf;

struct ScopedFacts {
    graph_files: GraphFiles,
    visible_paths: Option<VisiblePathSnapshot>,
    facts: Box<dyn TsFactLookup>,
}

pub(crate) struct PreparedGraph {
    pub(super) graph: DepGraph,
    pub(super) graph_files: GraphFiles,
    pub(super) inventory: PlanInventory,
    pub(super) server_route_closures: FxHashMap<String, PathSet>,
}

pub(super) fn build_prepared_graph(
    request: &PreparedTestPlanRequest,
) -> Result<PreparedGraph, String> {
    let (fact_plan, mut fact_context) = ts_fact_plan_and_context_for_plan_with_prepared(
        &request.root,
        request.graph_plan,
        &request.prepared_graph_config,
    );
    fact_context.set_fixture_reads(
        request
            .changes_input
            .as_ref()
            .and_then(super::super::plan::changes::ChangesInput::fixture_reads),
    );
    if !request.seed_inventory.needs_import_closure {
        return build_repository_graph(request, fact_plan, fact_context);
    }
    build_scoped_graph(request, fact_plan, fact_context)
}

fn build_scoped_graph(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: TsFactContext,
) -> Result<PreparedGraph, String> {
    let discovery_lookup = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        request.discovery_files.clone(),
        Vec::new(),
        &request.excluded_configs,
    );
    let session = AnalysisSession::disabled();
    let import_cache = ImportResolutionCache::sharing_exact_scopes();
    let resolver = ScopedImportResolver::new_in_session(
        &request.tsconfig_catalog,
        &discovery_lookup,
        session.as_ref(),
    )
    .with_shared_cache(&import_cache);
    let discovery_playwright =
        if request.graph_plan.playwright_routes || request.graph_plan.playwright_selectors {
            let discovery_visible = request
                .visible_paths
                .with_request_paths(&request.root, &request.discovery_files);
            request
                .prepared_graph_config
                .playwright_fact_plan(&request.root, &request.tsconfig, &discovery_visible)
                .map_err(|error| format!("{error:#}"))?
        } else {
            None
        };

    let explicit_set: PathSet = request
        .seed_inventory
        .explicit_inputs
        .iter()
        .cloned()
        .collect();
    let mut included_set: PathSet = request.seed_inventory.seed_files.iter().cloned().collect();
    let mut final_files = request.seed_inventory.seed_files.clone();
    let mut closure_count = 0usize;
    let mut frontier = initial_frontier(&final_files, &explicit_set, &request.excluded_configs);

    let ScopedFacts {
        graph_files: final_graph_files,
        visible_paths: final_visible,
        facts,
    } = crate::perf_trace::trace("tests_plan.facts", || -> Result<ScopedFacts, String> {
        if let Some(discovery_playwright) = discovery_playwright {
            let (graph_files, final_visible, facts) = collect_playwright_closure(
                request,
                fact_plan,
                fact_context,
                discovery_playwright,
                &discovery_lookup,
                &resolver,
                &explicit_set,
                &mut included_set,
                &mut final_files,
                &mut closure_count,
                frontier,
            )?;
            Ok(ScopedFacts {
                graph_files,
                visible_paths: Some(final_visible),
                facts,
            })
        } else {
            let mut ts_facts = request.prepared_test_projects.graph_facts().clone();
            while !frontier.is_empty() {
                let to_parse: Vec<PathBuf> = frontier
                    .iter()
                    .filter(|path| !ts_facts.contains_key(path))
                    .cloned()
                    .collect();
                if !to_parse.is_empty() {
                    ts_facts.extend(collect_ts_facts_with_context_and_sources(
                        &to_parse,
                        fact_plan,
                        &fact_context,
                        &request.sources,
                    ));
                }
                frontier = advance_frontier(
                    &frontier,
                    |path| ts_facts.get(path),
                    &resolver,
                    request.prepared_graph_config.workspace(),
                    &discovery_lookup,
                    &explicit_set,
                    &request.excluded_configs,
                    &mut included_set,
                    &mut final_files,
                    &mut closure_count,
                );
            }
            Ok(ScopedFacts {
                graph_files: build_final_graph_files(request, final_files),
                visible_paths: None,
                facts: Box::new(ts_facts) as Box<dyn TsFactLookup>,
            })
        }
    })?;

    let server_route_closures = collect_server_route_closures(
        request,
        facts.as_ref(),
        &resolver,
        &discovery_lookup,
        &explicit_set,
    );
    let final_visible = final_visible.unwrap_or_else(|| {
        request
            .visible_paths
            .with_request_paths(&request.root, final_graph_files.all())
    });
    // Closure classifications are exact for the final graph only when its
    // visible universe adds nothing the closure resolver could not see.
    let share_resolutions = final_graph_files
        .iter_visible()
        .all(|path| discovery_lookup.contains_visible(path));
    let graph = build_dep_graph(
        request,
        &final_graph_files,
        &final_visible,
        facts.as_ref(),
        share_resolutions.then_some(&import_cache),
    )?;
    let mut inventory = request.seed_inventory.inventory.clone();
    inventory.sources.imports = closure_count;
    inventory.total_files = final_graph_files.all().len();
    Ok(PreparedGraph {
        graph,
        graph_files: final_graph_files,
        inventory,
        server_route_closures,
    })
}

fn collect_server_route_closures(
    request: &PreparedTestPlanRequest,
    facts: &dyn TsFactLookup,
    resolver: &ScopedImportResolver<'_>,
    discovery_lookup: &GraphFiles,
    explicit_set: &PathSet,
) -> FxHashMap<String, PathSet> {
    let mut closures = fx_map();
    for (project, seeds) in &request.seed_inventory.server_route_seeds {
        let mut included: PathSet = seeds.iter().cloned().collect();
        let mut frontier = initial_frontier(seeds, explicit_set, &request.excluded_configs);
        let mut scratch_files = Vec::new();
        let mut scratch_count = 0usize;
        let mut complete = true;
        while !frontier.is_empty() {
            if !frontier_facts_complete(&frontier, facts) {
                complete = false;
                break;
            }
            frontier = advance_frontier(
                &frontier,
                |path| facts.get_ts_facts(path),
                resolver,
                request.prepared_graph_config.workspace(),
                discovery_lookup,
                explicit_set,
                &request.excluded_configs,
                &mut included,
                &mut scratch_files,
                &mut scratch_count,
            );
        }
        if complete {
            closures.insert(project.clone(), included);
        }
    }
    closures
}
