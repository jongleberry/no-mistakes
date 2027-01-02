use super::super::{CheckFactPlan, CheckFileFacts, PlaywrightFactPlan};
use crate::codebase::ts_source::FileIdMap;
use std::path::{Path, PathBuf};

pub(super) fn collect_test_partition(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    files: &[PathBuf],
    plan: CheckFactPlan,
    playwright: &PlaywrightFactPlan,
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &mut FileIdMap<CheckFileFacts>,
) {
    let files = files
        .iter()
        .filter(|path| !facts.contains_key(path))
        .cloned()
        .collect::<Vec<_>>();
    super::super::collect_helpers::insert_playwright_facts(
        session, root, &files, &plan, playwright, sources, facts,
    );
}

pub(super) fn with_imports(mut plan: CheckFactPlan) -> CheckFactPlan {
    plan.graph.imports = true;
    plan
}

pub(super) fn graph_plan(plan: &CheckFactPlan) -> CheckFactPlan {
    CheckFactPlan {
        component_calls: plan.component_calls.clone(),
        forbidden_call_arguments: plan.forbidden_call_arguments.clone(),
        postgres_importer_evidence: plan.needs_sql_importers(),
        graph: plan.graph,
        call_site_paths: plan.call_site_paths.clone(),
        nested_control_paths: plan.nested_control_paths.clone(),
        shared_pending_id_paths: plan.shared_pending_id_paths.clone(),
        retry_idempotency: plan.retry_idempotency,
        vitest_default_exclude_paths: plan.vitest_default_exclude_paths.clone(),
        csp_allowed_origins_paths: plan.csp_allowed_origins_paths.clone(),
        dynamodb_access_safety_scans: plan.dynamodb_access_safety_scans.clone(),
        complexity_paths: plan.complexity_paths.clone(),
        test_reliability_paths: plan.test_reliability_paths.clone(),
        test_body_paths: plan.test_body_paths.clone(),
        playwright_fixture_support: plan.playwright_fixture_support,
        test_reliability_project_lists: plan.test_reliability_project_lists,
        playwright_test_flow: plan.playwright_test_flow,
        graph_context: plan.graph_context.clone(),
        integration_runner_configs: plan.integration_runner_configs.clone(),
        ..CheckFactPlan::default()
    }
}

pub(super) fn has_indexable_graph_only(
    graph_only_files: &[PathBuf],
    playwright_only_sources: &[PathBuf],
) -> bool {
    graph_only_files
        .iter()
        .chain(playwright_only_sources)
        .any(|path| crate::codebase::dependencies::extract::is_indexable(path))
}
