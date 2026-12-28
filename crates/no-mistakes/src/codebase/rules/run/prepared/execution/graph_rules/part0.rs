use super::{
    forbidden_calls, rule_enabled, GraphRuleRequest, Result, RuleFinding, FORBIDDEN_CALLS,
};

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    let root = request.root;
    let config = request.config;
    let shared = request.shared;
    let prepared_graph = request.prepared_graph;
    let dependency_graph = request.dependency_graph;
    let tsconfig_catalog = request.tsconfig_catalog;
    let prepared_vitest_projects = request.prepared_vitest_projects;
    let prepared_playwright_projects = request.prepared_playwright_projects;
    if rule_enabled(
        config,
        crate::codebase::rules::PRODUCTION_EXPORTS_ONLY_USED_BY_TESTS,
    ) {
        let consumer = "production-exports-only-used-by-tests";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                let diagnostics = crate::perf_trace::rule(
                    "analysis.rules.production-exports-only-used-by-tests",
                    || {
                        crate::codebase::rules::production_exports_test_only::check_with_graph_and_session(
                            root,
                            config,
                            dependency_graph.expect(
                                "production-exports-only-used-by-tests requires canonical graph",
                            ),
                            shared,
                            session,
                        )
                    },
                )?;
                findings.extend(diagnostics.findings);
                advisories.extend(diagnostics.advisories);

                Ok(())
            })();
            if let Some(session) = session {
                session.capture_check_result(consumer, result)?;
            } else {
                result?;
            }
        }
    }
    if rule_enabled(config, FORBIDDEN_CALLS) {
        let consumer = "forbidden-calls";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                let diagnostics =
                    crate::perf_trace::rule("analysis.rules.forbidden-calls", || {
                        forbidden_calls::check_with_graph(
                            root,
                            config,
                            dependency_graph.expect("forbidden-calls requires canonical graph"),
                            prepared_vitest_projects,
                            prepared_playwright_projects,
                            shared.graph_file_universe(),
                            Some(shared),
                        )
                    })?;
                findings.extend(diagnostics.findings);
                advisories.extend(diagnostics.advisories);

                Ok(())
            })();
            settle_vitest_consumer(request, session, consumer, result)?;
        }
    }
    if rule_enabled(
        config,
        crate::codebase::rules::test_no_live_repository_scan::RULE_ID,
    ) && crate::codebase::rules::test_no_live_repository_scan::has_typescript_application(config)
    {
        let consumer = "test-no-live-repository-scan";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                let diagnostics =
                    crate::perf_trace::rule("analysis.rules.test-no-live-repository-scan", || {
                        crate::codebase::rules::test_no_live_repository_scan::check_with_graph(
                            crate::codebase::rules::rule_set::LiveScanGraphRequest {
                                root,
                                config,
                                graph: dependency_graph.expect(
                                    "test-no-live-repository-scan requires canonical graph",
                                ),
                                vitest: prepared_vitest_projects,
                                graph_files: shared.graph_file_universe(),
                                facts: shared,
                                tsconfig_catalog,
                                prepared_graph,
                                session,
                            },
                        )
                    })?;
                findings.extend(diagnostics.findings);
                advisories.extend(diagnostics.advisories);

                Ok(())
            })();
            settle_vitest_consumer(request, session, consumer, result)?;
        }
    }
    Ok(())
}

/// Records the unresolved Vitest projects and the failure of a rule that reads
/// them; without a session the failure ends the run.
fn settle_vitest_consumer(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    consumer: &'static str,
    result: Result<()>,
) -> Result<()> {
    let Some(session) = session else {
        return result;
    };
    forbidden_calls::report_unresolved_vitest(
        request.config,
        consumer,
        request.prepared_vitest_projects,
        session,
    );
    if let Err(error) = result {
        session.capture_application_error(
            request.root,
            request.config,
            consumer,
            request.shared.graph_file_universe(),
            error,
        )?;
    }
    Ok(())
}
