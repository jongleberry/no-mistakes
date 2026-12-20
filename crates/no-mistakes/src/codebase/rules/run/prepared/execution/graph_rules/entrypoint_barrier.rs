use super::{entrypoint_effect_barrier, rule_enabled, GraphRuleRequest, Result, RuleFinding};

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    if !rule_enabled(request.config, entrypoint_effect_barrier::RULE_ID) {
        return Ok(());
    }
    let consumer = entrypoint_effect_barrier::RULE_ID;
    if request.dependency_graph.is_none()
        && session.is_some_and(|session| !session.check_consumer_ready(consumer))
    {
        return Ok(());
    }
    let result = (|| -> Result<()> {
        findings.extend(crate::perf_trace::rule(
            "analysis.rules.entrypoint-effect-barrier",
            || {
                entrypoint_effect_barrier::check_with_graph_and_session(
                    request.root,
                    request.config,
                    request
                        .dependency_graph
                        .expect("entrypoint-effect-barrier requires canonical graph"),
                    request.shared,
                    request.sources,
                    request.inferred_roots,
                    session,
                )
            },
        )?);
        Ok(())
    })();
    if let Some(session) = session {
        session.capture_check_result(consumer, result)?;
    } else {
        result?;
    }
    Ok(())
}
