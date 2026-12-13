use super::{prepared::PreparedCheckInputs, setup::CheckPlan, AnalysisOptions};
use crate::check_parallel::{run_domain_checks_with_catalogs, DomainCheckInputs, DomainResults};
use anyhow::Result;
use no_mistakes::codebase::{
    analysis_session::AnalysisSession, check_facts::CheckFactMap, dependencies::graph::DepGraph,
    ts_source::SourceStore,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct ExecuteInputs<'a> {
    pub(super) session: &'a Arc<AnalysisSession>,
    pub(super) root: &'a Path,
    pub(super) config_path: &'a Option<PathBuf>,
    pub(super) tsconfig_path: &'a Option<PathBuf>,
    pub(super) prepared: &'a PreparedCheckInputs,
    pub(super) check_plan: &'a CheckPlan,
    pub(super) fs_files: &'a [PathBuf],
    pub(super) facts: &'a CheckFactMap,
    pub(super) dependency_graph: Option<Arc<DepGraph>>,
    pub(super) sources: &'a Arc<SourceStore>,
    pub(super) defer_suppression: bool,
    pub(super) options: &'a AnalysisOptions,
}

pub(super) fn run_domain_checks(input: ExecuteInputs<'_>) -> Result<DomainResults> {
    let prepared = input.prepared;
    let inputs = DomainCheckInputs {
        session: input.session.clone(),
        root: input.root,
        config_path: input.config_path,
        tsconfig_path: input.tsconfig_path,
        react_enabled: input.check_plan.react_enabled,
        queues_enabled: input.check_plan.queues_enabled,
        integration_enabled: input.check_plan.integration_enabled,
        unique_exports_enabled: input.check_plan.unique_exports_enabled,
        filesystem_rules_enabled: input.check_plan.filesystem_rules_enabled,
        discovered_files: input.fs_files,
        facts: input.facts,
        prepared_playwright: prepared.playwright.as_ref(),
        prepared_react: &prepared.react,
        prepared_graph: input.check_plan.prepared_graph.as_ref(),
        dependency_graph: input.dependency_graph,
        prepared_tsconfig: &prepared.tsconfig,
        prepared_tsconfig_catalog: &prepared.tsconfig_catalog,
        visible_paths: prepared.visible_paths.as_ref(),
        sources: Arc::clone(input.sources),
        inferred_roots: &prepared.inferred_roots,
        config: &prepared.config,
        codebase_config: &prepared.codebase_config,
        vitest_projects: prepared.vitest_projects.as_ref(),
        playwright_projects: prepared.playwright_projects.as_ref(),
        workflow_documents: prepared.workflow_documents.as_deref(),
        tsconfig_gate_project_inputs: prepared.tsconfig_gate_project_inputs.as_ref(),
        defer_suppression: input.defer_suppression,
    };
    no_mistakes::perf_trace::trace("check.analysis", || {
        run_domain_checks_with_catalogs(inputs, input.options)
    })
}
