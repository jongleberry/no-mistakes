use super::closure_edges::{advance_frontier, initial_frontier, ClosureFiles, ClosureScope};
use super::PreparedTestPlanRequest;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_wave_check_file_facts, CheckFactPlan, CheckFileFacts, PlaywrightFactPlan,
    PlaywrightSettingsKey,
};
use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::ts_resolver::{ImportResolutionCache, ScopedImportResolver};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactMap, TsFactPlan};
use crate::codebase::ts_source::{FileIdMap, VisiblePathSnapshot};
use crate::fx::PathSet;
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn initial_playwright_navigation_roots(
    request: &PreparedTestPlanRequest,
    discovery_playwright: &PlaywrightFactPlan,
    visible: &VisiblePathSnapshot,
) -> PathSet {
    let mut roots = PathSet::default();
    if !request.graph_plan.playwright_routes {
        return roots;
    }
    let selections = discovery_playwright.test_selections();
    for settings in request.prepared_graph_config.playwright_settings() {
        let Some((test_files, _)) = selections.get(&PlaywrightSettingsKey::new(settings)) else {
            continue;
        };
        if test_files.is_empty() {
            continue;
        }
        if !crate::playwright::analysis::pipeline_routes::shared_playwright_routes(
            &request.root,
            settings,
            None,
            visible,
        )
        .is_empty()
        {
            roots.extend(test_files.iter().map(|file| file.path.clone()));
        }
    }
    roots
}

#[allow(clippy::too_many_arguments)]
pub(super) fn precollect_playwright_navigation_files(
    request: &PreparedTestPlanRequest,
    graph_files: &GraphFiles,
    visible: &VisiblePathSnapshot,
    fact_plan: TsFactPlan,
    fact_context: &TsFactContext,
    playwright: &PlaywrightFactPlan,
    precollected_ts: &TsFactMap,
) -> FileIdMap<CheckFileFacts> {
    let nav_roots = initial_playwright_navigation_roots(request, playwright, visible);
    if nav_roots.is_empty() {
        return FileIdMap::with_inventory(Arc::clone(request.sources.inventory()));
    }
    let mut wave_context = fact_context.clone();
    if wave_context.visible_files.is_none() {
        let mut visible_files: Vec<PathBuf> = graph_files.iter_visible().cloned().collect();
        visible_files.extend(playwright.source_files().iter().cloned());
        wave_context.set_visible_files(visible_files);
    }
    let mut wave_nav_plan = CheckFactPlan {
        graph: TsFactPlan {
            playwright_navigation: true,
            imports: true,
            ..fact_plan
        },
        graph_context: wave_context,
        ..Default::default()
    };
    (crate::codebase::playwright_hooks::hooks().runner_plan)(
        &request.root,
        &mut wave_nav_plan,
        playwright,
        &request.sources,
    );
    let session = AnalysisSession::disabled();
    let import_cache = ImportResolutionCache::sharing_exact_scopes();
    let resolver = ScopedImportResolver::new_in_session(
        &request.tsconfig_catalog,
        graph_files,
        session.as_ref(),
    )
    .with_shared_cache(&import_cache);
    let explicit_set: PathSet = request
        .seed_inventory
        .explicit_inputs
        .iter()
        .cloned()
        .collect();
    let scope = ClosureScope {
        jest: Vec::new(),
        resolver: &resolver,
        workspace: request.prepared_graph_config.workspace(),
        lookup: graph_files,
        explicit_set: &explicit_set,
        excluded_configs: &request.excluded_configs,
    };
    let mut nav_root_paths: Vec<PathBuf> = nav_roots.iter().cloned().collect();
    crate::codebase::ts_source::sort_os_str_paths(&mut nav_root_paths);
    let mut files = ClosureFiles {
        included: nav_roots,
        paths: nav_root_paths.clone(),
        added_count: 0,
    };
    let mut frontier =
        initial_frontier(&nav_root_paths, scope.explicit_set, scope.excluded_configs);
    let mut precollected = FileIdMap::with_inventory(Arc::clone(request.sources.inventory()));
    while !frontier.is_empty() {
        let to_parse: Vec<PathBuf> = frontier
            .iter()
            .filter(|path| !precollected.contains_key(path) && !precollected_ts.contains_key(path))
            .cloned()
            .collect();
        if !to_parse.is_empty() {
            precollected.extend(collect_wave_check_file_facts(
                &request.root,
                &to_parse,
                &wave_nav_plan,
                playwright,
                &request.sources,
            ));
        }
        frontier = advance_frontier(
            &frontier,
            |path| {
                precollected
                    .get(path)
                    .map(|entry| entry.ts.as_ref())
                    .or_else(|| precollected_ts.get(path))
            },
            &scope,
            &mut files,
            None,
        );
    }
    precollected
}
