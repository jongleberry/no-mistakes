use super::{rule_enabled, DepGraph, Path, Result, RuleFinding};

pub(super) fn collect_diagnostics_rule(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    rule_id: &str,
    trace_name: &'static str,
    run: impl FnOnce(&DepGraph) -> Result<crate::codebase::rules::analysis_policy::AnalysisDiagnostics>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    if !rule_enabled(request.config, rule_id)
        || (request.dependency_graph.is_none()
            && session.is_some_and(|session| !session.check_consumer_ready(rule_id)))
    {
        return Ok(());
    }
    let graph = request
        .dependency_graph
        .expect("graph rule requires canonical graph");
    let result = crate::perf_trace::rule(trace_name, || run(graph));
    let output = match session {
        Some(session) => session.capture_check_result(rule_id, result)?,
        None => Some(result?),
    };
    if let Some(output) = output {
        findings.extend(output.findings);
        advisories.extend(output.advisories);
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub struct GraphRuleRequest<'a> {
    pub root: &'a Path,
    pub config: &'a crate::config::v2::NoMistakesConfig,
    pub(in crate::codebase::rules::run::prepared::execution) config_path: Option<&'a Path>,
    pub shared: &'a crate::codebase::check_facts::CheckFactMap,
    pub(in crate::codebase::rules::run::prepared::execution) prepared_graph:
        Option<&'a crate::codebase::dependencies::graph::PreparedGraphConfig>,
    pub dependency_graph: Option<&'a DepGraph>,
    pub(in crate::codebase::rules::run::prepared::execution) inferred_roots:
        Option<&'a crate::codebase::config::InferredRoots>,
    pub sources: Option<&'a crate::codebase::ts_source::SourceStore>,
    pub tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(in crate::codebase::rules::run::prepared::execution) prepared_vitest_projects:
        Option<&'a crate::codebase::rules::PreparedVitestProjectCatalog>,
    pub(in crate::codebase::rules::run::prepared::execution) prepared_playwright_projects:
        Option<&'a crate::codebase::rules::PreparedPlaywrightProjectCatalog>,
}

#[cfg(any(test, feature = "test-support"))]
impl<'a> GraphRuleRequest<'a> {
    pub fn for_test(
        root: &'a Path,
        config: &'a crate::config::v2::NoMistakesConfig,
        shared: &'a crate::codebase::check_facts::CheckFactMap,
        config_path: Option<&'a Path>,
    ) -> Self {
        Self {
            root,
            config,
            shared,
            config_path,
            prepared_graph: None,
            dependency_graph: None,
            inferred_roots: None,
            sources: None,
            tsconfig_catalog: None,
            prepared_vitest_projects: None,
            prepared_playwright_projects: None,
        }
    }
}
