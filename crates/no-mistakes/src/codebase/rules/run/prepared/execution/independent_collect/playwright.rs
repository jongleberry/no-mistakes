use super::{IndependentRuleRequest, Result, RuleChunk};

pub(in super::super) fn playwright(req: &IndependentRuleRequest<'_>) -> Result<RuleChunk> {
    if !crate::playwright::rules::configured(req.config) {
        return Ok(RuleChunk::from_findings(Vec::new()));
    }
    if req.prepared_playwright.is_none() && req.session.partial_checks_enabled() {
        for consumer in [
            crate::playwright::rules::PLAYWRIGHT_COVERAGE,
            crate::playwright::rules::PLAYWRIGHT_TEST_FLOW,
            crate::playwright::rules::PLAYWRIGHT_UNIQUE_TEST_IDS,
            crate::playwright::rules::PLAYWRIGHT_UNIQUE_HTML_IDS,
            crate::playwright::rules::PLAYWRIGHT_PREFER_TEST_ID_LOCATORS,
        ] {
            if req.config.rule_configured(consumer) && req.session.check_consumer_ready(consumer) {
                req.session.record_check_failure(
                    crate::codebase::check_outcome::CheckFailure::new(
                        consumer,
                        "prepared Playwright prerequisites are unavailable",
                    ),
                );
            }
        }
        return Ok(RuleChunk::from_findings(Vec::new()));
    }
    let output = crate::perf_trace::rule("analysis.rules.playwright-combined", || {
        match req.prepared_playwright {
            Some(prepared) => crate::playwright::rules::check_with_prepared_facts_outcome(
                req.root,
                req.config_path,
                req.config,
                req.shared,
                (prepared, req.session),
            ),
            None => crate::playwright::rules::check_with_facts_outcome(
                req.root,
                req.config_path,
                req.config,
                req.shared,
                req.session,
            ),
        }
    })
    .inspect_err(|_| {
        if let Some(prepared) = req.prepared_playwright {
            prepared.record_execution_analysis_gaps(req.root, req.session);
        }
    })?;
    let mut findings = output.findings;
    findings.extend(crate::playwright::rules::test_flow::check_prepared(
        req.root,
        req.config,
        req.shared,
        req.prepared_playwright,
        req.dependency_graph,
        req.session,
        req.sources,
    )?);
    Ok(RuleChunk {
        suppressed: Vec::new(),
        suppression_sources: std::iter::repeat_n(None, findings.len()).collect(),
        findings,
        advisories: output.advisories,
    })
}
