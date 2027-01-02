//! Graph and policy rule implementations registered directly above `no-mistakes-core`.

pub mod ast_grep_ignore_freshness;
pub(crate) mod call_site_allow;
pub mod cross_module;
pub mod declared_payload_compatibility;
pub mod dependency_license_policy;
pub mod entrypoint_effect_barrier;
pub mod forbidden_calls;
pub mod forbidden_dependencies;
pub mod forbidden_lint_suppressions;
pub mod forbidden_workspace_closure;
pub mod lint_rule_enforcement;
pub mod no_cross_package_relative_imports;
pub mod no_fresh_idempotency_key_in_retry;
pub mod no_mistakes_config;
pub mod no_single_enqueue_in_loop;
pub mod production_dependency_declarations;
pub mod production_exports_test_only;
pub mod query_reached_per_item;
pub mod required_entrypoint_reachability;
pub mod server_route_client_boundary;
pub mod tsconfig_alias_folder_mapping;
pub mod tsconfig_file_coverage;
pub mod unconstructed_error_class;
pub mod workspace_package_cycles;

use no_mistakes_core::codebase::rules::rule_set::graph_policy::{
    BoundaryRules, ExportDepRules, LintConfigRules, PolicyRules,
};
use no_mistakes_core::codebase::rules::rule_set::GraphPolicyRules;

/// Registered graph and policy rule table wired by the `no-mistakes` facade.
pub static RULES: GraphPolicyRules = GraphPolicyRules {
    query_reached_per_item_validate: query_reached_per_item::validate_rule,
    query_reached_per_item_check: query_reached_per_item::check_with_graph_and_session,
    entrypoint_effect_barrier_validate: entrypoint_effect_barrier::validate_rule,
    entrypoint_effect_barrier_check: entrypoint_effect_barrier::check_with_graph_and_session,
    no_single_enqueue_validate: no_single_enqueue_in_loop::validate_rule,
    no_single_enqueue_demands_analysis: no_single_enqueue_in_loop::demands_analysis,
    no_single_enqueue_graph_plan: no_single_enqueue_in_loop::graph_plan,
    no_single_enqueue_check: no_single_enqueue_in_loop::check_with_catalog,
    retry_idempotency_validate: no_fresh_idempotency_key_in_retry::validate_rule,
    retry_idempotency_collect_program: no_fresh_idempotency_key_in_retry::collect_program_opaque,
    retry_idempotency_check: no_fresh_idempotency_key_in_retry::check_with_graph,
    unconstructed_error_class_validate: unconstructed_error_class::validate_rule,
    unconstructed_error_class_check: unconstructed_error_class::check_with_graph,
    required_entrypoint_reachability_validate: required_entrypoint_reachability::validate_rule,
    required_entrypoint_reachability_check:
        required_entrypoint_reachability::check_with_graph_and_inferred,
    export_dep: ExportDepRules {
        production_exports_validate: production_exports_test_only::validate_rule,
        production_exports_uses_csharp_projects: production_exports_test_only::uses_csharp_projects,
        production_exports_check: production_exports_test_only::check_with_graph_and_session,
        forbidden_workspace_closure_validate: forbidden_dependencies::validate::workspace_closure,
        forbidden_workspace_closure_check:
            forbidden_workspace_closure::check_with_files_and_sources,
        forbidden_calls_validate: forbidden_calls::validate_rule,
        forbidden_calls_graph_plan: forbidden_calls::graph_plan,
        forbidden_calls_check: forbidden_calls::check_with_graph,
        forbidden_dependencies_validate: forbidden_dependencies::validate::dependencies,
        forbidden_dependencies_check_with_config: forbidden_dependencies::check_with_config,
        forbidden_dependencies_diagnostics:
            forbidden_dependencies::diagnostics_with_prepared_facts_and_graph,
        cross_module_validate_component_spreads: cross_module::validate_component_spreads,
        cross_module_check: cross_module::check,
        relative_imports_accept_options: no_cross_package_relative_imports::accept_declared_options,
        relative_imports_validate_options: no_cross_package_relative_imports::validate_options,
        relative_imports_check: no_cross_package_relative_imports::check,
    },
    policy: PolicyRules {
        declared_payload_diagnostics:
            declared_payload_compatibility::diagnostics_with_files_and_sources,
        dependency_license_validate: dependency_license_policy::validate_rule,
        dependency_license_diagnostics:
            dependency_license_policy::diagnostics_with_files_and_sources,
        production_dep_check:
            production_dependency_declarations::check_with_files_sources_and_facts,
    },
    boundary: BoundaryRules {
        server_route_validate: server_route_client_boundary::validate_rule,
        server_route_extract_program: server_route_client_boundary::extract_scoped_program,
        server_route_configured_native_paths:
            server_route_client_boundary::native::configured_native_paths,
        server_route_extract_native: server_route_client_boundary::native::extract_native,
        server_route_uses_csharp_projects: server_route_client_boundary::uses_csharp_projects,
        server_route_check: server_route_client_boundary::check,
        server_route_diagnostics:
            server_route_client_boundary::diagnostics_with_facts_for_aggregate_and_session,
        workspace_cycles_validate: workspace_package_cycles::validate_rule,
        workspace_cycles_check: workspace_package_cycles::check_with_files_and_sources,
        tsconfig_alias_validate: tsconfig_alias_folder_mapping::validate_rule,
        tsconfig_alias_check: tsconfig_alias_folder_mapping::check,
        tsconfig_alias_diagnostics:
            tsconfig_alias_folder_mapping::diagnostics_with_files_and_sources,
        tsconfig_coverage_validate: tsconfig_file_coverage::validate_rule,
        tsconfig_coverage_check: tsconfig_file_coverage::check_with_files_and_sources,
    },
    lint_config: LintConfigRules {
        forbidden_lint_validate: forbidden_lint_suppressions::validate_rule,
        forbidden_lint_collect_opaque: forbidden_lint_suppressions::collect_opaque,
        forbidden_lint_collect_non_ts_opaque: forbidden_lint_suppressions::collect_non_ts_opaque,
        forbidden_lint_required_files: forbidden_lint_suppressions::required_files,
        forbidden_lint_attribute_paths: forbidden_lint_suppressions::attribute_paths::selected,
        forbidden_lint_application_has_files:
            forbidden_lint_suppressions::application_has_files_with_inferred,
        forbidden_lint_check_with_files: forbidden_lint_suppressions::check_with_files,
        forbidden_lint_check_prepared: forbidden_lint_suppressions::check_prepared,
        lint_enforcement_validate: lint_rule_enforcement::validate_rule,
        lint_enforcement_required_files: lint_rule_enforcement::required_files,
        lint_enforcement_covered_files: lint_rule_enforcement::covered_files,
        lint_enforcement_coalesce: lint_rule_enforcement::coalesce,
        lint_enforcement_check_with_files: lint_rule_enforcement::check_with_files,
        lint_enforcement_check_prepared: lint_rule_enforcement::check_prepared,
        ast_grep_validate: ast_grep_ignore_freshness::validate_rule,
        ast_grep_check: ast_grep_ignore_freshness::check_with_files_and_sources,
        no_mistakes_config_validate: no_mistakes_config::validate_rule,
        no_mistakes_config_check: no_mistakes_config::check_with_files_and_sources,
    },
};

#[cfg(test)]
pub(crate) mod tests;

type SourcedFilesRuleFn = fn(
    &std::path::Path,
    &no_mistakes_core::config::v2::NoMistakesConfig,
    &[std::path::PathBuf],
    &no_mistakes_core::codebase::ts_source::SourceStore,
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>>;

pub(crate) fn check_with_sources_for_files(
    root: &std::path::Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    all_files: &[std::path::PathBuf],
    run: SourcedFilesRuleFn,
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(all_files);
    run(root, config, all_files, &sources)
}
