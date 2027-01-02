use super::{CheckFactMap, CheckFactPlan, CheckFactStats, CheckFileFacts, PlaywrightFactPlan};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_source::FileIdMap;
use dashmap::DashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod entrypoints;
mod exports;
pub(super) use remaining::project_sql;
pub(super) mod remaining;

pub(crate) use super::collect_helpers::graph_only_files;
pub(super) use super::collect_helpers::request_sources;
use super::collect_helpers::uncollected_files;
pub(super) use super::collect_helpers::{
    collect_fact_map_sequential_with_sources, collect_fact_map_with_sources,
};
pub use entrypoints::{
    collect_check_facts, collect_check_facts_with_graph_files_and_playwright,
    collect_check_facts_with_graph_files_playwright_and_session,
    collect_check_facts_with_graph_files_playwright_and_sources,
    collect_check_facts_with_graph_files_playwright_sources_and_session,
    collect_check_facts_with_playwright, collect_check_facts_with_playwright_and_session,
    collect_check_facts_with_supplemental_call_sites, collect_prepared_check_facts,
};
#[doc(hidden)]
pub use entrypoints::{
    collect_check_facts_with_precollected_file_facts,
    collect_check_facts_with_precollected_graph_facts_and_sources, collect_wave_check_file_facts,
};

fn collect_check_facts_inner(
    session: super::FactRequest<'_>,
    root: &Path,
    file_scope: (Vec<PathBuf>, Vec<PathBuf>, bool),
    mut plan: CheckFactPlan,
    playwright: Option<PlaywrightFactPlan>,
    sources: Arc<crate::codebase::ts_source::SourceStore>,
    supplemental: super::SupplementalFactInput<'_, FileIdMap<CheckFileFacts>>,
) -> CheckFactMap {
    let ts = supplemental.facts;
    let mut ts = if ts.is_empty() {
        FileIdMap::with_inventory(Arc::clone(sources.inventory()))
    } else {
        ts
    };
    let (files, graph_files, graph_files_complete) = file_scope;
    let graph_only_files = graph_only_files(&files, &graph_files);
    let mut collected_ts_plan = if graph_only_files.iter().any(|path| is_indexable(path)) {
        plan.graph
    } else {
        plan.collected_ts_plan()
    };
    let mut stats = CheckFactStats {
        files_discovered: files.len() + graph_only_files.len(),
        ..CheckFactStats::default()
    };
    let playwright = playwright.as_ref();
    let mut graph_plan = CheckFactPlan {
        postgres_importer_evidence: plan.needs_sql_importers(),
        component_calls: plan.component_calls.clone(),
        forbidden_call_arguments: plan.forbidden_call_arguments.clone(),
        graph: plan.graph,
        call_site_paths: plan.call_site_paths.clone(),
        graph_context: plan.graph_context.clone(),
        nested_control_paths: Arc::clone(&plan.nested_control_paths),
        shared_pending_id_paths: Arc::clone(&plan.shared_pending_id_paths),
        retry_idempotency: plan.retry_idempotency,
        vitest_default_exclude_paths: Arc::clone(&plan.vitest_default_exclude_paths),
        csp_allowed_origins_paths: Arc::clone(&plan.csp_allowed_origins_paths),
        dynamodb_access_safety_scans: Arc::clone(&plan.dynamodb_access_safety_scans),
        complexity_paths: Arc::clone(&plan.complexity_paths),
        test_reliability_paths: Arc::clone(&plan.test_reliability_paths),
        test_body_paths: Arc::clone(&plan.test_body_paths),
        playwright_fixture_support: plan.playwright_fixture_support,
        test_reliability_project_lists: plan.test_reliability_project_lists,
        integration_runner_configs: plan.integration_runner_configs.clone(),
        ..CheckFactPlan::default()
    };
    let mut export_projection = None;
    let (mut ts, integration_runner_configs) = crate::perf_trace::trace("parse", || {
        let ((collected, mut integration_runner_configs), helper_facts) =
            super::collect_prepared_runner_facts(
                session,
                root,
                (&files, &graph_only_files),
                (&plan, &graph_plan),
                playwright,
                Arc::clone(&sources),
                &ts,
            );
        ts.extend(collected);
        let helper_paths = helper_facts.keys().cloned().collect::<HashSet<_>>();
        super::collect_helpers::extend_missing_helper_facts(&mut ts, helper_facts);
        if graph_files_complete && playwright.is_none() {
            if let Some(scope) = plan.export_scope.take().filter(|s| s.matches(plan.graph)) {
                export_projection = Some(exports::collect(
                    session,
                    root,
                    &sources,
                    (&graph_files, &graph_only_files),
                    (&plan, &graph_plan),
                    &mut ts,
                    &scope,
                ));
                scope.reduce(&mut plan.graph);
                scope.reduce(&mut graph_plan.graph);
                scope.reduce(&mut collected_ts_plan);
            }
        }
        let remaining_files = uncollected_files(&files, &ts, &helper_paths);
        let remaining_graph_files = uncollected_files(&graph_only_files, &ts, &helper_paths);
        ts.extend(collect_fact_map_with_sources(
            session,
            root,
            &remaining_files,
            &plan,
            playwright,
            &sources,
        ));
        ts.extend(collect_fact_map_with_sources(
            session,
            root,
            &remaining_graph_files,
            &graph_plan,
            playwright,
            &sources,
        ));
        integration_runner_configs.extend(super::runner_config_facts(&ts));
        (ts, integration_runner_configs)
    });
    let (additional, vitest_exclude_imports) = remaining::prepare(
        session,
        root,
        &sources,
        &plan,
        supplemental.call_sites,
        &mut ts,
    );
    stats.files_discovered += additional;
    super::playwright_provenance::project(session, root, &sources, &plan, &mut ts);
    for (path, facts) in &ts {
        if facts.fact_extraction_panicked {
            if let Some(error) = &facts.ts.operational_error {
                crate::codebase::fact_panic::record(session.session, path, error);
            }
        }
    }
    let files_parsed = ts.values().filter(|facts| facts.parsed).count();
    let parse_errors = ts
        .values()
        .filter(|facts| facts.parse_error.is_some())
        .count();
    let unproven_member_query_sql = project_sql(session, root, &plan, &sources, &mut ts);
    let mut map = CheckFactMap {
        postgres_executor_warning_scans: Arc::clone(&plan.postgres_executor_warning_scans),
        sql_application: None,
        sql_verdicts: None,
        baseline_sql_gaps: None,
        test_body_selection: plan.test_body_selection.clone(),
        duplicate_body_identities: None,
        query_gaps: Arc::default(),
        sql_advisories: Arc::default(),
        accepted_statement_bounds: super::accepted_bounds::empty_sink(),
        companion_import_plans: Arc::clone(&plan.companion_import_plans),
        call_site_paths: Arc::clone(&plan.call_site_paths),
        postgres_payload: Default::default(),
        integration_route_links: Default::default(),
        playwright_resolution: None,
        files,
        graph_files,
        graph_files_complete,
        queue_paths: plan.queue.then(|| plan.queue_paths.clone()),
        ts: ts.map_values(Arc::new),
        vitest_exclude_imports,
        export_projection,
        graph_plan: collected_ts_plan,
        bun_configs: Arc::default(),
        integration_runner_configs,
        playwright_source_files: Arc::new(Vec::new()),
        playwright_test_files_by_project: Arc::new(Vec::new()),
        playwright_test_files_by_settings: Arc::default(),
        playwright_matcher_warnings: Arc::default(),
        stats: CheckFactStats {
            files_parsed,
            parse_errors,
            ..stats
        },
        app_selector_occurrences_cache: Arc::new(DashMap::new()),
        playwright_routes_cache: Arc::new(DashMap::new()),
        app_text_targets_cache: Arc::new(DashMap::new()),
        route_reachable_files_cache: Arc::new(DashMap::new()),
        unproven_member_query_sql,
    };
    map.postgres_payload =
        (crate::codebase::postgres_analysis::hooks().prepare)(root, &sources, &plan, &map);
    map
}
