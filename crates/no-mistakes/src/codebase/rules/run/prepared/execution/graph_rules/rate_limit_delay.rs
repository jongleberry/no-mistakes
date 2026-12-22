use super::{
    no_single_enqueue_in_loop, queue_rate_limit_error_delay, rule_enabled, GraphRuleRequest,
    Result, RuleFinding,
};

pub(super) fn collect_catalog_rule<D>(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    rule_id: &str,
    trace_name: &'static str,
    run: impl FnOnce(Option<no_single_enqueue_in_loop::modules::ModuleCatalog<'_>>) -> Result<D>,
    extend: impl FnOnce(D),
) -> Result<()> {
    if !rule_enabled(request.config, rule_id) {
        return Ok(());
    }
    if request.dependency_graph.is_none()
        && !session.is_none_or(|session| session.check_consumer_ready(rule_id))
    {
        return Ok(());
    }
    let result = (|| -> Result<()> {
        let catalog = no_single_enqueue_in_loop::module_catalog(
            request.tsconfig_catalog,
            request.sources,
            session,
        );
        let diagnostics = crate::perf_trace::rule(trace_name, || run(catalog))?;
        extend(diagnostics);
        Ok(())
    })();
    if let Some(session) = session {
        session.capture_check_result(rule_id, result)?;
    } else {
        result?;
    }
    Ok(())
}

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    collect_catalog_rule(
        request,
        session,
        queue_rate_limit_error_delay::RULE_ID,
        "analysis.rules.queue-rate-limit-error-delay",
        |catalog| {
            queue_rate_limit_error_delay::check_with_catalog(
                request.root,
                request.config,
                request.dependency_graph,
                request.shared,
                catalog,
            )
        },
        |diagnostics| {
            findings.extend(diagnostics.findings);
            advisories.extend(diagnostics.advisories);
        },
    )
}
