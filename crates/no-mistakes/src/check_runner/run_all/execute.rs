use super::{prepared::PreparedCheckInputs, setup::CheckPlan, AnalysisOptions};
use crate::check_parallel::{DomainCheckInputs, DomainResults};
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
    pub(super) dependency_graph: Option<Arc<DepGraph>>,
    pub(super) sources: &'a Arc<SourceStore>,
    pub(super) defer_suppression: bool,
    pub(super) options: &'a AnalysisOptions,
}

pub(super) fn run_domain_checks(
    facts: &mut CheckFactMap,
    allow_release: bool,
    input: ExecuteInputs<'_>,
) -> Result<DomainResults> {
    no_mistakes::perf_trace::trace("check.analysis", || {
        let mut pending = None;
        let mut checks = crate::check_parallel::begin(
            domains(&input, facts),
            input.options,
            allow_release.then_some(&mut pending),
        )?;
        if let Some(stage) = pending {
            crate::invocation::check_timeout()?;
            if let Some(observer) =
                crate::diagnostics::current().filter(|observer| observer.detailed())
            {
                observer.increment("check.postgres_graph_stages", 1);
            }
            facts.release_before_postgres();
            stage.finish(&domains(&input, facts), &mut checks)?;
        }
        Ok(checks)
    })
}

fn domains<'a>(input: &'a ExecuteInputs<'_>, facts: &'a CheckFactMap) -> DomainCheckInputs<'a> {
    let prepared = input.prepared;
    DomainCheckInputs {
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
        facts,
        prepared_playwright: prepared.playwright.as_ref(),
        prepared_react: &prepared.react,
        prepared_graph: input.check_plan.prepared_graph.as_ref(),
        dependency_graph: input.dependency_graph.clone(),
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
    }
}
