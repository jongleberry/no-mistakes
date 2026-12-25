use super::{GraphRuleRequest, OnceLock, ProjectedGraph, Result, RuleFinding};
use crate::codebase::rules::postgres_explain_write_rollback::{
    diagnostics_with_graph, graph_plan, RULE_ID,
};

/// Configured transaction factories or rollback helpers make this a graph rule.
pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
    projection: &OnceLock<ProjectedGraph>,
) -> Result<()> {
    if graph_plan(request.config).is_none() {
        return Ok(());
    }
    let sources = request
        .sources
        .expect("prepared rules provide the request source store");
    super::collect_diagnostics_rule(
        request,
        session,
        RULE_ID,
        "analysis.rules.postgres-explain-write-rollback",
        |graph| {
            diagnostics_with_graph(
                request.root,
                request.config,
                request.shared,
                sources,
                graph,
                projection,
            )
        },
        findings,
        advisories,
    )
}
