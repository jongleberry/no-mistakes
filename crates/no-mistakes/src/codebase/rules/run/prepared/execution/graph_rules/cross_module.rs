use super::{GraphRuleRequest, Result, RuleFinding};
use crate::codebase::rules::cross_module;

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    for rule in cross_module::RULES {
        super::collect_diagnostics_rule(
            request,
            session,
            rule,
            rule,
            |graph| cross_module::check(graph, request.config, request.shared, rule),
            findings,
            advisories,
        )?;
    }
    Ok(())
}
