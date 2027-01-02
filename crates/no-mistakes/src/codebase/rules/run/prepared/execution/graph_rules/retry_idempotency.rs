use super::{no_fresh_idempotency_key_in_retry, GraphRuleRequest, Result, RuleFinding};

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    super::collect_diagnostics_rule(
        request,
        session,
        no_fresh_idempotency_key_in_retry::RULE_ID,
        "analysis.rules.no-fresh-idempotency-key-in-retry",
        |_| no_fresh_idempotency_key_in_retry::check_with_graph(request, session),
        findings,
        advisories,
    )
}
