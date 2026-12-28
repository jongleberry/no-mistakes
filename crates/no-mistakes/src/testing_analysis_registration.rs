use crate::codebase::rules::rule_set;
use crate::codebase::rules::{
    coverage_producer_assertion_owner, test_no_live_repository_scan,
    test_no_unmocked_dynamic_imports::{self, config as dynamic_config},
    vitest_default_excludes, vitest_project_policy,
};
use crate::codebase::test_discovery::traversal;
use crate::codebase::testing_analysis::{
    self, integration::PreparedIntegrationRunnerConfigs, Hooks,
};
use crate::integration_tests;

static TESTING_HOOKS: Hooks = Hooks {
    prepare_framework_catalog: traversal::prepare_tsconfig_catalog_with_framework_projects,
    excluded_config_paths: traversal::excluded_config_paths,
    test_filters_from_prepared: traversal::test_filters_from_prepared,
    new_test_filter: traversal::new_test_filter,
    test_filter_from_visible: traversal::test_filter_from_visible,
    legacy_filter_from_visible: dynamic_config::runner_test_filter_from_visible,
    dynamic_imports_rule_id: test_no_unmocked_dynamic_imports::RULE_ID,
    needs_playwright_configs: dynamic_config::needs_playwright_configs,
    needs_vitest_configs: dynamic_config::needs_vitest_configs,
    jest_config_paths: dynamic_config::jest_config_paths,
    vitest_roots_configured: test_no_live_repository_scan::vitest_roots_configured,
    collect_reliability: |demand, source, program, semantic| {
        (rule_set::testing().test_reliability.collect_reliability)(demand, source, program, semantic)
    },
    collect_fixture_initializers:
        no_mistakes_testing_engine::test_reliability::playwright_provenance_ast::fixture_initializers,
    has_local_project_list_exports: |program| {
        (rule_set::testing().test_reliability.has_local_project_list_exports)(program)
    },
    collect_exported_project_lists: |source, program, semantic| {
        (rule_set::testing().test_reliability.collect_exported_project_lists)(
            source, program, semantic,
        )
    },
    collect_test_bodies: |semantic, source, tokens| {
        (rule_set::testing().test_no_duplicate_bodies.collect_test_bodies)(semantic, source, tokens)
    },
    has_vitest_candidate_exports: vitest_default_excludes::has_candidate_exports,
    collect_vitest_excludes: vitest_default_excludes::collect_prepared,
    vitest_policy_rule_id: vitest_project_policy::RULE_ID,
    vitest_policy_diagnostics: vitest_project_policy::diagnostics_with_files_and_sources,
    assertion_owner_rule_id: coverage_producer_assertion_owner::RULE_ID,
    assertion_ownership_edges: coverage_producer_assertion_owner::ownership_edges,
    integration_test_discovery_scope: integration_tests::config::test_discovery_scope,
    analyze_integration_program: integration_tests::analysis::analyze_program_with_test_discovery,
    runner_parse_program: PreparedIntegrationRunnerConfigs::parse_program,
    runner_parse_error: PreparedIntegrationRunnerConfigs::parse_error,
    runner_parse_path_for_facts:
        PreparedIntegrationRunnerConfigs::parse_path_for_facts_with_session,
    runner_warm_parse_all: |runner| {
        let _ = runner.parse_all();
    },
    runner_with_request_cache: |runner, plan, sources, run| {
        runner.with_request_cache_and_sources(plan, sources, run).1
    },
    reverse_query_test_impact: crate::tests::run_reverse_query_test_impact,
};

ctor::declarative::ctor! {
    // SAFETY: The constructor only installs an immutable table of function pointers.
    #[ctor(unsafe)]
    fn register_testing_analysis() {
        testing_analysis::register(&TESTING_HOOKS);
    }
}
