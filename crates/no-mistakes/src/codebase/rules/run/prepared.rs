use super::super::{
    entrypoint_effect_barrier, no_fresh_idempotency_key_in_retry, no_single_enqueue_in_loop,
    postgres_sql_cross_file, query_reached_per_item, queue_no_enqueue_in_transaction,
    queue_rate_limit_error_delay,
};
use super::{
    any_codebase_rule_enabled, forbidden_calls, forbidden_dependencies, nextjs_no_api_routes,
    nextjs_no_caching, require_storybook_stories, required_entrypoint_reachability, rule_enabled,
    server_route_client_boundary, suppress_rule_findings_with_sources,
    test_no_unmocked_dynamic_imports, unconstructed_error_class, PreparedRuleFindings, RuleFinding,
    FORBIDDEN_CALLS, FORBIDDEN_DEPENDENCIES, NEXTJS_NO_API_ROUTES, NEXTJS_NO_CACHING,
    REQUIRED_ENTRYPOINT_REACHABILITY, REQUIRE_STORYBOOK_STORIES, SERVER_ROUTE_CLIENT_BOUNDARY,
    TEST_NO_UNMOCKED_DYNAMIC_IMPORTS, UNCONSTRUCTED_ERROR_CLASS,
};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use anyhow::Result;
use std::path::Path;

mod execution;
#[cfg(feature = "test-support")]
pub(crate) use execution::graph_rule_findings_with_session;
pub use execution::partial_graph_plan;
pub use execution::GraphRuleRequest;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

/// Preloaded inputs for the aggregate rules check.
///
/// This keeps the aggregate `check` path from reloading configuration while
/// leaving the standalone rule-check entry points unchanged.
#[doc(hidden)]
pub struct PreparedRulesCheck<'a> {
    pub session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    pub root: &'a Path,
    pub config_path: Option<&'a Path>,
    pub tsconfig_path: Option<&'a Path>,
    pub shared: &'a crate::codebase::check_facts::CheckFactMap,
    pub prepared_playwright: Option<&'a crate::playwright::rules::PreparedPlaywrightRules>,
    pub config: &'a crate::config::v2::NoMistakesConfig,
    pub prepared_graph: Option<&'a crate::codebase::dependencies::graph::PreparedGraphConfig>,
    pub prepared_tsconfig: &'a crate::codebase::ts_resolver::TsConfig,
    pub prepared_tsconfig_catalog: &'a crate::codebase::ts_resolver::TsConfigCatalog,
    pub prepared_vitest_projects: Option<&'a crate::codebase::rules::PreparedVitestProjectCatalog>,
    pub prepared_playwright_projects:
        Option<&'a crate::codebase::rules::PreparedPlaywrightProjectCatalog>,
    pub inferred_roots: Option<&'a crate::codebase::config::InferredRoots>,
    pub sources: Option<&'a crate::codebase::ts_source::SourceStore>,
}

/// Shared-config entry point used by the aggregate `check` command.
#[doc(hidden)]
pub fn canonical_graph_plan(
    config: &crate::config::v2::NoMistakesConfig,
) -> Option<GraphBuildPlan> {
    graph_plan_with_forbidden(config, forbidden_dependencies::graph_plan(config))
}

/// Fallible graph-plan construction for check, CLI, and N-API request paths.
#[doc(hidden)]
pub fn try_canonical_graph_plan(
    config: &crate::config::v2::NoMistakesConfig,
) -> Result<Option<GraphBuildPlan>> {
    Ok(graph_plan_with_forbidden(
        config,
        forbidden_dependencies::try_graph_plan(config)?,
    ))
}

fn graph_plan_with_forbidden(
    config: &crate::config::v2::NoMistakesConfig,
    forbidden_dependencies_plan: Option<GraphBuildPlan>,
) -> Option<GraphBuildPlan> {
    let mut plan = GraphBuildPlan::default();
    let mut needed = false;
    if config.rule_configured(crate::playwright::rules::PLAYWRIGHT_TEST_FLOW) {
        // Flow reads runtime entries from import records. Shared workspace
        // edges must keep the TypeScript projection for all other rules.
        plan.include(GraphBuildPlan::imports_and_workspace());
        needed = true;
    }
    if let Some(cross_module) = super::super::cross_module::graph_plan(config) {
        plan.include(cross_module);
        needed = true;
    }
    if let Some(test_plan) = super::super::test_correspondence::graph_plan(config) {
        plan.include(test_plan);
        needed = true;
    }
    if let Some(export_plan) = super::super::production_exports_test_only::graph_plan(config) {
        plan.include(export_plan);
        needed = true;
    }
    if config.rule_configured(super::super::postgres_held_client::RULE_ID) {
        plan.calls = true;
        plan.imports = true;
        plan.held_client_facts = true;
        needed = true;
    }
    if config.rule_configured(queue_no_enqueue_in_transaction::RULE_ID) {
        plan.calls = true;
        plan.imports = true;
        plan.builtin_receivers = true;
        plan.scoped_transaction_handles = config
            .rule_applications(queue_no_enqueue_in_transaction::RULE_ID)
            .iter()
            .any(|rule| rule.options.get("beginTransactions").is_some());
        needed = true;
    }
    if config.rule_configured(super::super::coverage_producer_assertion_owner::RULE_ID) {
        plan.calls = true;
        plan.assertion_owners = true;
        needed = true;
    }
    if rule_enabled(config, TEST_NO_UNMOCKED_DYNAMIC_IMPORTS)
        || config.rule_configured(super::super::NO_CROSS_PACKAGE_RELATIVE_IMPORTS)
    {
        plan.include(GraphBuildPlan::imports_and_workspace());
        needed = true;
    }
    for demand in [
        required_entrypoint_reachability::graph_plan(config),
        super::super::nextjs_no_interrupt_below_loading::graph_plan(config),
        forbidden_dependencies_plan,
        forbidden_calls::graph_plan(config),
        super::super::test_no_live_repository_scan::graph_plan(config),
        unconstructed_error_class::graph_plan(config),
        query_reached_per_item::graph_plan(config),
        entrypoint_effect_barrier::graph_plan(config),
        no_single_enqueue_in_loop::graph_plan(config),
        no_fresh_idempotency_key_in_retry::graph_plan(config),
        queue_rate_limit_error_delay::graph_plan(config),
        postgres_sql_cross_file::graph_plan(config),
        super::super::postgres_explain_write_rollback::graph_plan(config),
        super::super::nested_controls::graph_plan(config),
        super::super::shared_pending_id::graph_plan(config),
    ]
    .into_iter()
    .flatten()
    {
        plan.include(demand);
        needed = true;
    }
    needed.then_some(plan.without_jsdoc_imports())
}

/// Whether configured graph-backed rules require files outside the filesystem check scope.
#[doc(hidden)]
pub fn canonical_graph_requires_full_file_universe(
    config: &crate::config::v2::NoMistakesConfig,
) -> bool {
    config.rule_configured(crate::playwright::rules::PLAYWRIGHT_TEST_FLOW)
        || super::super::cross_module::configured(config)
        || config.rule_configured(super::super::coverage_producer_assertion_owner::RULE_ID)
        || config.rule_configured(query_reached_per_item::RULE_ID)
        || config.rule_configured(entrypoint_effect_barrier::RULE_ID)
        || config.rule_configured(queue_no_enqueue_in_transaction::RULE_ID)
        || config.rule_configured(super::super::postgres_held_client::RULE_ID)
        || super::super::postgres_explain_write_rollback::graph_plan(config).is_some()
        || postgres_sql_cross_file::needs_deep_analysis(config)
        || required_entrypoint_reachability::graph_plan(config).is_some()
        || config.rule_configured(FORBIDDEN_DEPENDENCIES)
        || config.rule_configured(super::super::NO_CROSS_PACKAGE_RELATIVE_IMPORTS)
        || config.rule_configured(super::super::TEST_CORRESPONDENCE)
        || config.rule_configured(FORBIDDEN_CALLS)
        || config.rule_configured(super::super::NEXTJS_NO_INTERRUPT_BELOW_LOADING)
        || super::super::test_no_live_repository_scan::has_typescript_application(config)
        || config.rule_configured(UNCONSTRUCTED_ERROR_CLASS)
        || config.rule_configured(super::super::production_exports_test_only::RULE_ID)
        || no_single_enqueue_in_loop::demands_analysis(config)
        || no_fresh_idempotency_key_in_retry::demands_analysis(config)
        || queue_rate_limit_error_delay::demands_analysis(config)
        || config.rule_configured(super::super::nested_controls::RULE_ID)
        || config.rule_configured(super::super::shared_pending_id::RULE_ID)
}

pub fn run_check_with_config_and_facts_and_playwright(
    inputs: PreparedRulesCheck<'_>,
) -> Result<Vec<RuleFinding>> {
    run_check_with_config_facts_playwright_and_graph(inputs, None)
}

pub fn run_check_with_config_facts_playwright_and_graph(
    inputs: PreparedRulesCheck<'_>,
    dependency_graph: Option<&DepGraph>,
) -> Result<Vec<RuleFinding>> {
    Ok(execution::run(inputs, dependency_graph, None, false)?.findings)
}

#[doc(hidden)]
pub fn run_check_with_config_facts_playwright_and_graph_with_suppression(
    inputs: PreparedRulesCheck<'_>,
    dependency_graph: Option<&DepGraph>,
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<PreparedRuleFindings> {
    execution::run(inputs, dependency_graph, Some(sources), defer_suppression)
}

#[cfg(feature = "test-support")]
pub use execution::collect_rate_limit;
