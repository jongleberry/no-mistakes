pub(crate) mod asynq;
pub(crate) mod celery;
mod native;

use super::transaction_typescript;
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::rules::rule_set::GraphRule;
use no_mistakes_core::codebase::rules::{host::GraphRuleRequest, RuleFinding};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::RULE_ID;

pub(crate) const RULE: GraphRule = GraphRule {
    validate: transaction_typescript::validate_options,
    check,
};

fn check(
    request: &GraphRuleRequest<'_>,
    _session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let graph = request
        .dependency_graph
        .expect("graph rule requires canonical graph");
    let mut result =
        transaction_typescript::check(request.root, request.config, graph, request.shared)?;
    asynq::collect(request, &mut result)?;
    celery::collect(request, &mut result)?;
    native::collect(request, &mut result)?;
    Ok(result)
}
