pub use super::advisory_rules::ADVISORY_RULE_IDS;
#[doc(hidden)]
pub mod github_actions_no_poll_wait_job {
    pub use super::super::github_actions_workflow_files::no_poll_wait_job::{
        diagnostics_with_files_and_sources, RULE_ID,
    };
}

pub mod github_actions_env_policy {
    pub use super::super::github_actions_workflow_files::env_policy::{
        diagnostics_with_files_and_sources, diagnostics_with_files_sources_and_snapshot, RULE_ID,
    };
}
pub mod github_actions_pr_diff_range {
    pub use super::super::github_actions_workflow_files::pr_diff_range::{
        diagnostics_with_files_and_sources, RULE_ID,
    };
}
pub use super::filesystem_dispatch::{
    run_filesystem_rules, run_filesystem_rules_with_config,
    run_filesystem_rules_with_config_and_snapshot,
    run_filesystem_rules_with_config_snapshot_and_vitest_catalog,
    run_filesystem_rules_with_config_snapshot_catalog_and_sources,
    run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts,
    run_filesystem_rules_with_config_snapshot_catalog_sources_facts_and_suppression,
    run_filesystem_rules_with_files, run_filesystem_rules_with_visible_and_snapshot,
};
pub use super::ids::*;
#[doc(hidden)]
pub use super::playwright_project_catalog::{
    prepare_playwright_project_catalog, PreparedPlaywrightProjectCatalog,
};
#[doc(hidden)]
pub use super::run::{
    canonical_graph_plan, canonical_graph_requires_full_file_universe, partial_graph_plan,
    run_check_with_config_facts_playwright_and_graph,
    run_check_with_config_facts_playwright_and_graph_with_suppression, try_canonical_graph_plan,
};
pub use super::run::{
    run_check, run_check_with_config_and_facts_and_playwright, run_check_with_facts,
    run_check_with_facts_and_playwright, PreparedRulesCheck,
};
#[doc(hidden)]
pub use super::target_warnings::prepare_runner_projects;
#[cfg(not(feature = "test-support"))]
pub(crate) use super::validate_options::validate_rule_options;
#[cfg(feature = "test-support")]
pub use super::validate_options::validate_rule_options;
#[doc(hidden)]
pub use super::validate_options::{rule_target_errors, validate_rule_options_for_session};
pub(crate) use super::vitest_project_catalog::record_unresolved_vitest_projects;
#[doc(hidden)]
pub use super::vitest_project_catalog::{
    prepare_vitest_project_catalog, PreparedVitestProjectCatalog, UNRESOLVED_VITEST_PROJECTS,
};

#[doc(hidden)]
pub use super::file_matching::matching_files;
#[doc(hidden)]
pub use super::selected_files::{
    coverage_scope, select_with_scope, selected_rule_files,
    selected_rule_files_matching_with_sources, selected_rule_files_with_sources, RuleGlobFilter,
};
#[doc(hidden)]
pub use super::source_access::read_language_source;
#[doc(hidden)]
pub use super::source_access::source_store_for_files;
#[doc(hidden)]
pub use super::suppression::suppress_rule_findings_with_sources;
pub(crate) use super::suppression::suppress_rule_findings_with_sources_except;
#[doc(hidden)]
pub use super::suppression::{
    suppress_domain_findings_with_source_files, suppress_domain_findings_with_source_locations,
    suppress_domain_findings_with_sources, SuppressedFinding, SuppressionTarget,
};
#[doc(hidden)]
pub use super::suppression::{suppress_rule_findings_for_path, suppress_rule_findings_with_source};

#[doc(hidden)]
pub use super::finding::rule_enabled;
pub use no_mistakes_rule_kernel::finding::{FindingCause, RuleFinding};

#[doc(hidden)]
pub use super::catalog_rule::run_catalog_rule;
pub(crate) use super::entrypoints::{
    borrowed_source_rule_entrypoints, diagnostic_source_rule_entrypoints,
    prepared_rule_entrypoints, prepared_source_rule_entrypoints,
    registered_borrowed_source_rule_entrypoints, registered_prepared_check_entrypoints,
    source_rule_entrypoints,
};
pub(crate) use super::masked_source::{scan_masked_file, scan_masked_files, MaskedFileContext};
#[doc(hidden)]
pub use super::postgres_findings::{LocatedRuleFinding, PostgresFindings};
pub(crate) use super::prepared_facts::schema_options;
#[doc(hidden)]
pub use super::prepared_facts::{
    check_prepared_schema_rule, check_prepared_sql_rule, check_with_borrowed_source_store,
    check_with_source_store, prepare_sql_rule_facts, run_included_postgres_rule,
    run_prepared_file_rule, run_rule_applications, selected_schema_catalog,
};
#[doc(hidden)]
pub use super::prepared_postgres_scan::{
    collect_prepared_sql_inputs, prepared_statements, ts_and_rust_sql_files,
};
#[doc(hidden)]
pub use super::rule_context::PreparedRuleContext;
pub(crate) use super::selected_files::*;
#[doc(hidden)]
pub use super::sort_findings::{sort_by_file, sort_findings};
pub(crate) use super::sql_glob_rules::run_sql_rule_with_glob_filters;
pub(crate) use super::target_roots::target_project_root;
#[doc(hidden)]
pub use super::target_roots::{
    file_allowed_by_roots_and_skip, skip_dir_set, target_roots, target_roots_with_inferred,
};
#[doc(hidden)]
pub use super::variant_findings::{index_sql_variants, VariantFindingDedup};
