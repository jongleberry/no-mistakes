use super::{rate_limit_delay, GraphRuleRequest, Result, RuleFinding};
use crate::codebase::rules::gh_api_argument_safety;

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    rate_limit_delay::collect_catalog_rule(
        request,
        session,
        gh_api_argument_safety::RULE_ID,
        "analysis.rules.gh-api-argument-safety",
        |catalog| {
            gh_api_argument_safety::check_with_catalog(
                request.root,
                request.config,
                request.dependency_graph,
                request.shared,
                request.sources,
                catalog,
            )
        },
        |diagnostics| {
            findings.extend(diagnostics.findings);
            advisories.extend(diagnostics.advisories);
        },
    )
}
