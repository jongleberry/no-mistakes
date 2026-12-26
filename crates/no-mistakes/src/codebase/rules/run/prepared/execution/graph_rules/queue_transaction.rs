use super::{GraphRuleRequest, Result, RuleFinding};
use crate::codebase::rules::queue_no_enqueue_in_transaction::RULE_ID;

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
        |_| {
            let rules = crate::codebase::rules::rule_set::installed();
            (rules.queue_no_enqueue_in_transaction.check)(request, session)
        },
        findings,
        advisories,
    )
}

// Keep the existing test paths and shard assignments when loading the facade.
#[cfg(test)]
mod asynq {
    mod tests;
}
#[cfg(test)]
mod celery {
    mod tests;
}
