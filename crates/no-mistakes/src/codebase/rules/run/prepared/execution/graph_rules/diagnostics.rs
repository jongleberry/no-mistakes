use super::*;

pub(super) fn collect_diagnostics_rule(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    rule_id: &str,
    trace_name: &'static str,
    run: impl FnOnce(&DepGraph) -> Result<crate::codebase::rules::analysis_policy::AnalysisDiagnostics>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    if !request.config.rule_configured(rule_id)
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
        Some(session) => {
            let output = session.capture_check_result(rule_id, result)?;
            if output.is_none() {
                session.record_application_failure_analysis_gaps(
                    request.root,
                    request.config,
                    rule_id,
                    request.shared.graph_file_universe(),
                )?;
            }
            output
        }
        None => Some(result?),
    };
    if let Some(output) = output {
        findings.extend(output.findings);
        advisories.extend(output.advisories);
    }
    Ok(())
}
