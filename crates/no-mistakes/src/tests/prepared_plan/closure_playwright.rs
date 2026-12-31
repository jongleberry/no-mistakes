use super::closure_edges::{advance_frontier, ClosureFiles, ClosureScope};
use super::PreparedTestPlanRequest;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_precollected_file_facts, collect_wave_check_file_facts, CheckFactPlan,
    CheckFileFacts, PlaywrightFactPlan,
};
use crate::codebase::dependencies::graph::{GraphFiles, TsFactLookup};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use crate::codebase::ts_source::{FileIdMap, VisiblePathSnapshot};
use std::path::PathBuf;
use std::sync::Arc;

#[path = "closure_playwright_nav.rs"]
mod nav;
#[path = "closure_playwright_svelte.rs"]
mod svelte;

pub(super) fn collect_playwright_closure(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: TsFactContext,
    discovery_playwright: PlaywrightFactPlan,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    mut frontier: Vec<PathBuf>,
) -> Result<(GraphFiles, VisiblePathSnapshot, Box<dyn TsFactLookup>), String> {
    let mut wave_context = fact_context.clone();
    wave_context.set_visible_files(request.discovery_files.clone());
    let mut wave_plan = CheckFactPlan {
        graph: fact_plan,
        graph_context: wave_context,
        ..Default::default()
    };
    (crate::codebase::playwright_hooks::hooks().runner_plan)(
        &request.root,
        &mut wave_plan,
        &discovery_playwright,
        &request.sources,
    );
    if discovery_playwright
        .integration_route_settings()
        .next()
        .is_some()
    {
        wave_plan.graph.imports = true;
    }
    let mut precollected = seed_precollected_check_facts(request, &discovery_playwright);
    if request.graph_plan.playwright_routes
        && !request
            .prepared_graph_config
            .playwright_scope()
            .no_page_specs
    {
        frontier = nav::collect_spec_closure(
            request,
            &wave_plan,
            &discovery_playwright,
            scope,
            files,
            &mut precollected,
            frontier,
        );
    }
    svelte::expand_sveltekit_components(
        request,
        fact_plan,
        &fact_context,
        scope,
        files,
        &precollected,
        &mut frontier,
    );
    while !frontier.is_empty() {
        let to_parse: Vec<PathBuf> = frontier
            .iter()
            .filter(|path| !precollected.contains_key(path))
            .cloned()
            .collect();
        if !to_parse.is_empty() {
            collect_wave_check_file_facts(
                &request.root,
                &to_parse,
                &wave_plan,
                &discovery_playwright,
                &request.sources,
                &mut precollected,
            );
        }
        frontier = advance_frontier(
            &frontier,
            |path| precollected.get(path).map(|entry| entry.ts.as_ref()),
            scope,
            files,
        );
    }
    let graph_files = super::closure_edges::build_final_graph_files_excluding(
        request,
        std::mem::take(&mut files.paths),
        scope.lookup.unparsed_emitted_outputs(),
    );
    let final_visible = request
        .visible_paths
        .with_request_paths(&request.root, graph_files.all());
    final_visible.inherit_sveltekit_workspace_from(&request.visible_paths, &request.root);
    let final_playwright = request.planning_playwright_facts(&final_visible)?;
    let final_plan = CheckFactPlan {
        graph: fact_plan,
        graph_context: fact_context,
        ..Default::default()
    };
    if let Some(final_playwright) = final_playwright.as_ref() {
        remove_selectorless_precollected_sources(
            &mut precollected,
            &discovery_playwright,
            final_playwright,
        );
    }
    let check_facts = collect_check_facts_with_precollected_file_facts(
        AnalysisSession::disabled().as_ref().into(),
        &request.root,
        (
            Vec::new(),
            graph_files
                .iter_visible()
                .filter(|path| !scope.lookup.is_unparsed_emitted_output(path))
                .cloned()
                .collect(),
        ),
        final_plan,
        final_playwright,
        Arc::clone(&request.sources),
        precollected,
    );
    Ok((graph_files, final_visible, Box::new(check_facts)))
}

fn remove_selectorless_precollected_sources(
    precollected: &mut FileIdMap<CheckFileFacts>,
    discovery_playwright: &PlaywrightFactPlan,
    final_playwright: &PlaywrightFactPlan,
) {
    let stale = precollected
        .keys()
        .filter(|path| {
            discovery_playwright.source_plans_for(path).next().is_none()
                && final_playwright.source_plans_for(path).next().is_some()
        })
        .cloned()
        .collect::<Vec<_>>();
    for path in stale {
        precollected.remove(&path);
    }
}

fn seed_precollected_check_facts(
    request: &PreparedTestPlanRequest,
    discovery_playwright: &PlaywrightFactPlan,
) -> FileIdMap<CheckFileFacts> {
    let routes = request.prepared_test_projects.graph_route_occurrences();
    FileIdMap::from_iter_with_inventory(
        request
            .prepared_test_projects
            .graph_facts()
            .iter()
            .filter(|(path, _)| {
                !discovery_playwright.contains_source(path)
                    && discovery_playwright.file(path).is_none()
            })
            .map(|(path, ts)| {
                (
                    path.clone(),
                    CheckFileFacts {
                        ts: Arc::new(ts.clone()),
                        source: ts.source.clone(),
                        parse_error: ts.parse_error.clone(),
                        parsed: true,
                        integration_route_occurrences: routes
                            .get(path)
                            .cloned()
                            .unwrap_or_default(),
                        ..CheckFileFacts::default()
                    },
                )
            }),
        Arc::clone(request.sources.inventory()),
    )
}
