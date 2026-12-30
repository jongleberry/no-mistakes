use super::closure_edges::{initial_frontier, ClosureFiles, ClosureScope};
use super::closure_playwright::collect_playwright_closure;
use super::closure_repo::{
    build_dep_graph, build_final_graph_files, build_repository_graph, config_independent_files,
    ScopedFacts,
};
use super::closure_server::collect_server_route_closures;
use super::{JsonAssetSelection, PreparedTestPlanRequest};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan_with_prepared, DepGraph, GraphFiles, GraphImportResolver,
};
use crate::codebase::ts_resolver::ImportResolutionCache;
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use crate::fx::{FxHashMap, PathSet};
use crate::tests::PlanInventory;

pub(crate) struct PreparedGraph {
    pub(super) graph: DepGraph,
    pub(super) skipped_warning: Option<crate::tests::Warning>,
    pub(super) json_assets: JsonAssetSelection,
    pub(super) graph_files: GraphFiles,
    /// Files that no tsconfig problem can change.
    pub(super) config_independent: PathSet,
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
    if request.graph_plan.barrel_reexport_selectors {
        fact_context.vitest_diff_files = request
            .collected
            .diff_files
            .iter()
            .map(|patch| patch.path.clone())
            .collect::<PathSet>()
            .into();
    }
    fact_context.set_fixture_reads(
        request
            .changes_input
            .as_ref()
            .and_then(super::super::plan::changes::ChangesInput::fixture_reads),
    );
    fact_context.injected_require = true;
    fact_context.plan_links = request.sources.plan_links.get().cloned();
    fact_context.json_key_uses = request.json_assets.uses.clone();
    let discovery_lookup = super::skipped::discovery_lookup(request);
    if !request.seed_inventory.needs_import_closure && !discovery_lookup.has_skipped_candidates() {
        return build_repository_graph(request, fact_plan, fact_context, discovery_lookup);
    }
    build_scoped_graph(request, fact_plan, fact_context, discovery_lookup)
}

fn build_scoped_graph(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: TsFactContext,
    discovery_lookup: GraphFiles,
) -> Result<PreparedGraph, String> {
    let session = AnalysisSession::disabled();
    let directory_cache = request.package_manifest_analysis.directory_cache.as_ref();
    let import_cache = directory_cache
        .cloned()
        .unwrap_or_else(|| std::sync::Arc::new(ImportResolutionCache::sharing_exact_scopes()));
    let resolver = GraphImportResolver::new_lazy(
        &request.tsconfig,
        Some(&request.tsconfig_catalog),
        &discovery_lookup,
        None,
        Some(&import_cache),
        session.as_ref(),
    );
    let discovery_playwright = if request.graph_plan.playwright_routes
        || request.graph_plan.playwright_integration_routes
        || request.graph_plan.playwright_selectors
    {
        let discovery_visible = request
            .visible_paths
            .with_request_paths(&request.root, &request.discovery_files);
        request
            .prepared_graph_config
            .scoped_playwright_fact_plan(
                &request.root,
                &request.tsconfig,
                &discovery_visible,
                Some(&request.tsconfig_catalog),
            )
            .map_err(|error| format!("{error:#}"))?
    } else {
        None
    };
    let explicit_set = PathSet::from_iter(request.seed_inventory.explicit_inputs.iter().cloned());
    let scope = ClosureScope {
        session: &session,
        // Admit mapped candidates to the shared fact pass. Only the owning
        // project emits edges in the lazy setup traversal.
        jest: request.prepared_test_projects.jest_mappers(),
        resolver: &resolver,
        workspace: request.prepared_graph_config.workspace(),
        lookup: &discovery_lookup,
        explicit_set: &explicit_set,
        excluded_configs: &request.excluded_configs,
    };
    let mut files = ClosureFiles {
        included: request.seed_inventory.seed_files.iter().cloned().collect(),
        paths: request.seed_inventory.seed_files.clone(),
        added_count: 0,
    };
    let frontier = initial_frontier(&files.paths, scope.explicit_set, scope.excluded_configs);

    let ScopedFacts {
        graph_files: mut final_graph_files,
        visible_paths: final_visible,
        facts,
    } = crate::perf_trace::trace("tests_plan.facts", || -> Result<ScopedFacts, String> {
        if let Some(discovery_playwright) = discovery_playwright {
            let (graph_files, final_visible, facts) = collect_playwright_closure(
                request,
                fact_plan,
                fact_context,
                discovery_playwright,
                &scope,
                &mut files,
                frontier,
            )?;
            Ok(ScopedFacts {
                graph_files,
                visible_paths: Some(final_visible),
                facts,
            })
        } else {
            let facts = super::closure_facts::collect_ts_closure_facts(
                request,
                fact_plan,
                &fact_context,
                &scope,
                &mut files,
                frontier,
            );
            Ok(ScopedFacts {
                graph_files: build_final_graph_files(request, std::mem::take(&mut files.paths)),
                visible_paths: None,
                facts,
            })
        }
    })?;
    final_graph_files.project_skipped_imports(&discovery_lookup, &session);
    let server_route_closures = collect_server_route_closures(request, facts.as_ref(), &scope);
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
    // Selections depend only on the catalog. Discard visibility-dependent
    // resolutions when the final graph added files outside discovery.
    if !share_resolutions && directory_cache.is_some() {
        import_cache.clear();
    }
    let graph = build_dep_graph(
        request,
        &final_graph_files,
        &final_visible,
        facts.as_ref(),
        (share_resolutions || directory_cache.is_some()).then_some(&import_cache),
    )?;
    let mut inventory = request.seed_inventory.inventory.clone();
    inventory.sources.imports = files.added_count;
    inventory.total_files = final_graph_files.all().len();
    Ok(PreparedGraph {
        json_assets: request
            .json_assets
            .select(&request.root, &graph, &final_graph_files),
        graph,
        config_independent: config_independent_files(&final_graph_files, facts.as_ref(), fact_plan),
        skipped_warning: super::skipped::warning(
            request,
            fact_plan,
            &discovery_lookup,
            &final_graph_files,
            facts.as_ref(),
        ),
        graph_files: final_graph_files,
        inventory,
        server_route_closures,
    })
}
