use super::{GraphRuleRequest, OnceLock, ProjectedGraph, Result, RuleFinding};
use crate::codebase::rules::postgres_held_client::{check, RULE_ID};

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
    projection: &OnceLock<ProjectedGraph>,
) -> Result<()> {
    super::collect_diagnostics_rule(
        request,
        session,
        RULE_ID,
        "analysis.rules.postgres-held-client-imported-calls",
        |graph| {
            check(
                request.root,
                request.config,
                graph,
                request.shared,
                session,
                projection,
            )
        },
        findings,
        advisories,
    )
}
