use super::graph_rules::graph_rule_findings_with_session;
use super::helpers::{storybook_findings, StorybookFindingsRequest};
use super::independent::{IndependentRuleRequest, RuleChunk};
use super::{
    graph_rules, nextjs_no_api_routes, nextjs_no_caching, rule_enabled,
    server_route_client_boundary, test_no_unmocked_dynamic_imports, Result, NEXTJS_NO_API_ROUTES,
    NEXTJS_NO_CACHING, REQUIRE_STORYBOOK_STORIES, SERVER_ROUTE_CLIENT_BOUNDARY,
    TEST_NO_UNMOCKED_DYNAMIC_IMPORTS,
};

mod playwright;
pub(super) use playwright::playwright;

pub(super) fn dynamic_imports(req: &IndependentRuleRequest<'_>) -> Result<RuleChunk> {
    if !rule_enabled(req.config, TEST_NO_UNMOCKED_DYNAMIC_IMPORTS) {
        return Ok(RuleChunk::from_findings(Vec::new()));
    }
    let findings = crate::perf_trace::rule(
        "analysis.rules.test-no-unmocked-dynamic-imports",
        || {
            test_no_unmocked_dynamic_imports::check_with_prepared_facts_graph_and_session_with_suppression(
            test_no_unmocked_dynamic_imports::PreparedFactsGraphRequest {
                root: req.root,
                config: req.config,
                tsconfig_catalog: req.prepared_tsconfig_catalog,
                shared: req.shared,
                graph: req
                    .dependency_graph
                    .expect("dynamic-import rule requires canonical graph"),
                session: req.session,
                sources: req.sources,
                defer_suppression: req.defer_suppression,
            },
        )
        },
    )?;
    Ok(RuleChunk {
        suppressed: Vec::new(),
        findings: findings.findings,
        suppression_sources: findings.suppression_sources,
        advisories: findings.advisories,
    })
}

pub(super) fn boundary(req: &IndependentRuleRequest<'_>) -> Result<RuleChunk> {
    if !rule_enabled(req.config, SERVER_ROUTE_CLIENT_BOUNDARY) {
        return Ok(RuleChunk::from_findings(Vec::new()));
    }
    crate::perf_trace::rule("analysis.rules.server-route-client-boundary", || {
        let output =
            server_route_client_boundary::diagnostics_with_facts_for_aggregate_and_session(
                req.root,
                req.config,
                req.shared,
                req.sources,
                req.inferred_roots,
                req.defer_suppression,
                Some(req.session),
            )?;
        let mut chunk = RuleChunk::from_findings(output.findings);
        chunk.advisories = output.advisories;
        Ok(chunk)
    })
}

pub(super) fn api_routes(req: &IndependentRuleRequest<'_>) -> Result<RuleChunk> {
    if !rule_enabled(req.config, NEXTJS_NO_API_ROUTES) {
        return Ok(RuleChunk::from_findings(Vec::new()));
    }
    crate::perf_trace::rule("analysis.rules.nextjs-no-api-routes", || {
        Ok(RuleChunk::from_findings(
            nextjs_no_api_routes::check_with_facts_for_aggregate(
                req.root,
                req.config,
                req.shared,
                req.inferred_roots,
                req.defer_suppression,
            )?,
        ))
    })
}

pub(super) fn caching(req: &IndependentRuleRequest<'_>) -> Result<RuleChunk> {
    if !rule_enabled(req.config, NEXTJS_NO_CACHING) {
        return Ok(RuleChunk::from_findings(Vec::new()));
    }
    crate::perf_trace::rule("analysis.rules.nextjs-no-caching", || {
        let diagnostics = nextjs_no_caching::diagnostics_with_facts_for_aggregate(
            req.root,
            req.config,
            req.shared,
            req.inferred_roots,
            req.defer_suppression,
        )?;
        let mut chunk = RuleChunk::from_findings(diagnostics.findings);
        chunk.advisories = diagnostics.advisories;
        Ok(chunk)
    })
}

pub(super) fn storybook(req: &IndependentRuleRequest<'_>) -> Result<RuleChunk> {
    if !rule_enabled(req.config, REQUIRE_STORYBOOK_STORIES) {
        return Ok(RuleChunk::from_findings(Vec::new()));
    }
    crate::perf_trace::rule("analysis.rules.require-storybook-stories", || {
        let diagnostics = storybook_findings(StorybookFindingsRequest {
            root: req.root,
            config: req.config,
            prepared_tsconfig_catalog: req.prepared_tsconfig_catalog,
            shared: req.shared,
            inferred_roots: req.inferred_roots,
            session: req.session,
            defer_suppression: req.defer_suppression,
            sources: req.sources,
        })?;
        let mut chunk = RuleChunk::from_findings(diagnostics.findings);
        chunk.advisories = diagnostics.advisories;
        Ok(chunk)
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "independent_collect_tests.rs"]
mod tests;

pub(super) fn graph_rules(req: &IndependentRuleRequest<'_>) -> Result<RuleChunk> {
    let collect = || {
        graph_rule_findings_with_session(
            graph_rules::GraphRuleRequest {
                root: req.root,
                config: req.config,
                config_path: req.config_path,
                shared: req.shared,
                prepared_graph: req.prepared_graph,
                dependency_graph: req.dependency_graph,
                inferred_roots: req.inferred_roots,
                sources: Some(req.sources),
                tsconfig_catalog: Some(req.prepared_tsconfig_catalog),
                prepared_vitest_projects: req.prepared_vitest_projects,
                prepared_playwright_projects: req.prepared_playwright_projects,
            },
            Some(req.session),
        )
    };
    let diagnostics = if req.dependency_graph.is_some() {
        crate::diagnostics::measure_if_enabled(
            "rules.execute.graph_consumers",
            crate::diagnostics::TimingKind::Parallel,
            collect,
        )
        .0
    } else {
        collect()
    }?;
    let mut chunk = RuleChunk::from_findings(diagnostics.findings);
    chunk.advisories = diagnostics.advisories;
    chunk.suppressed = diagnostics.suppressed;
    Ok(chunk)
}
