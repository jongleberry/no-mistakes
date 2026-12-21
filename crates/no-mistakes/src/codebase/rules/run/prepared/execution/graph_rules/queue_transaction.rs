mod asynq;
mod celery;
mod native;
use super::{GraphRuleRequest, Result, RuleFinding};
use crate::codebase::rules::queue_no_enqueue_in_transaction::{check, RULE_ID};

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    super::collect_diagnostics_rule(
        request,
        session,
        RULE_ID,
        "analysis.rules.queue-no-enqueue-in-transaction",
        |graph| {
            let mut result = check(request.root, request.config, graph, request.shared)?;
            asynq::collect(request, &mut result)?;
            celery::collect(request, &mut result)?;
            native::collect(request, &mut result)?;
            Ok(result)
        },
        findings,
        advisories,
    )
}
