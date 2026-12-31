//! PostgreSQL rule registration above `no-mistakes-core`.

pub mod analysis_hooks;
#[cfg(feature = "test-instrumentation")]
pub mod annotation_modules;
pub mod postgres;
pub use analysis_hooks::ANALYSIS_HOOKS;
pub use postgres::check_analysis::ext::{CheckFactMapPostgresExt, CheckFileFactsPostgresExt};

use no_mistakes_core::codebase::rules::rule_set::{
    PostgresHeldClientHooks, PostgresLockInventoryHooks, PostgresRules, PostgresSqlShapePolicyHooks,
};

mod catalog_incomplete;
mod embedded_rules;
mod empty_replay;
mod entrypoints;
mod graph_rules;
mod native_sql_advice;
mod schema_rules;
mod simple_schema_rule;
mod sql_glob_rules;
mod validate;
mod validate_embedded;
mod validate_graph;

// Schema and catalog rules
pub mod postgres_array_columns;
pub mod postgres_catalog_counts;
pub mod postgres_column_check_constraints;
pub mod postgres_column_naming;
pub mod postgres_column_requires_trigger;
pub mod postgres_constraint_validate;
pub mod postgres_duplicate_function_body;
pub mod postgres_finite_text_columns;
pub mod postgres_fk_index;
pub mod postgres_identifier_length;
pub mod postgres_key_column_types;
pub mod postgres_materialized_view_shape;
pub mod postgres_no_add_column;
pub mod postgres_object_naming;
pub mod postgres_polymorphic_target;
pub mod postgres_redundant_index;
pub mod postgres_relational_storage;
pub mod postgres_require_fk_on_delete;
pub mod postgres_require_named_constraints;
pub mod postgres_required_comments;
pub mod postgres_status_with_lifecycle_timestamps;
pub mod postgres_table_shape;

// Embedded-SQL rules
pub mod postgres_bounded_statements;
pub mod postgres_conflict_ordering;
pub mod postgres_explicit_columns;
pub mod postgres_generated_column_predicates;
pub mod postgres_grouping_not_aggregation;
pub mod postgres_idempotent_insert;
pub mod postgres_indexed_predicates;
pub mod postgres_json_relation_ids;
pub mod postgres_lock_inventory;
pub mod postgres_lock_ordering;
pub mod postgres_lock_reason;
pub mod postgres_lock_written_rows_only;
pub mod postgres_no_duplicate_keyed_lookups;
pub mod postgres_no_generated_column_writes;
pub mod postgres_no_offset;
pub mod postgres_no_test_state_mutation;
pub mod postgres_no_transformed_uuid_predicates;
pub mod postgres_require_query_annotation;
pub mod postgres_required_predicates;
pub mod postgres_sql_shape_policy;

// Graph, cross-file, diagnostic, and executor rules
pub mod postgres_explain_write_rollback;
pub mod postgres_held_client;
pub mod postgres_no_mutable_sql_registry;
pub mod postgres_no_unbounded_sql_identifier;
mod postgres_sql_cross_file;
pub mod postgres_sql_fragment_escape;
pub mod postgres_sql_statement_policy;
pub mod postgres_unanalyzable_schema;
pub mod postgres_undeclared_executors;
pub mod postgres_unmatched_executors;

pub(crate) use entrypoints::{
    check_prepared_sql_rule, prepared_rule_entrypoints, schema_rule_with_config_entries,
};
pub(crate) use no_mistakes_core::codebase::rules::selected_files::{
    selected_rule_files, RuleGlobFilter,
};
pub(crate) use no_mistakes_core::codebase::rules::{
    allow_audit, catalog_rule, check_prepared_schema_rule, check_with_source_store,
    collect_prepared_sql_inputs, config_diagnostic, configured_root, entry_messages,
    file_allowed_by_roots_and_skip, nextjs_redirect_destinations, path_filter, rule_enabled,
    run_catalog_rule, run_included_postgres_rule, run_prepared_file_rule, run_rule_applications,
    schema_options, selected_rule_files_with_sources, selected_schema_catalog, skip_dir_set,
    sort_findings, source_store_for_files, standalone_migration,
    suppress_rule_findings_with_sources, target_roots, PostgresFindings, PreparedRuleContext,
    RuleFinding,
};
pub(crate) use simple_schema_rule::{
    collect_schema_facts_with_stale_audit, run_simple_schema_rule,
};
pub(crate) use sql_glob_rules::run_sql_rule_with_glob_filters;

pub static RULES: PostgresRules = PostgresRules {
    validate: validate::validate,
    run_filesystem: schema_rules::run_filesystem,
    run_diagnostics: embedded_rules::run_diagnostics,
    run_graph: graph_rules::collect,
    catalog_incomplete_warnings: catalog_incomplete::HOOKS,
    lock_inventory: PostgresLockInventoryHooks {
        require_standalone_application: embedded_rules::require_standalone_lock_inventory,
        collect_inventory: postgres_lock_inventory::inventory_with_files_sources_and_facts,
    },
    sql_shape_policy: PostgresSqlShapePolicyHooks {
        requires_schema_catalog: postgres_sql_shape_policy::requires_schema_catalog,
        uses_schema_evidence: postgres_sql_shape_policy::uses_schema_evidence,
        catalog_shapes_configured: postgres_sql_shape_policy::catalog_shapes_configured,
        configure_embedded_profile: postgres_sql_shape_policy::configure_embedded_profile,
        run_prepared: postgres_sql_shape_policy::check_with_files_sources_and_facts,
    },
    lock_written_rows_only_requires_catalog:
        postgres_lock_written_rows_only::requires_schema_catalog,
    lock_written_rows_only_uses_migration_evidence:
        postgres_lock_written_rows_only::uses_migration_evidence,
    empty_replay_finding: embedded_rules::empty_replay_finding,
    test_state_mutation_matcher: embedded_rules::test_state_mutation_matcher,
    benchmark_bounds: postgres_bounded_statements::benchmark_offenders,
    unanalyzable_schema_diagnostics: postgres_unanalyzable_schema::diagnostics,
    unanalyzable_schema_diagnostics_for_rule: postgres_unanalyzable_schema::diagnostics_for_rule,
    undeclared_executors_check: postgres_undeclared_executors::check,
    explain_write_rollback_required_files: postgres_explain_write_rollback::required_files,
    held_client: PostgresHeldClientHooks {
        checkout_methods: postgres_held_client::checkout_methods,
        factory_end_groups: postgres_held_client::factory_end_groups,
    },
};

#[cfg(test)]
ctor::declarative::ctor! {
    // SAFETY: Test binary registers immutable static hook tables once at startup.
    #[ctor(unsafe)]
    fn register_postgres_for_unit_tests() {
        no_mistakes_core::codebase::postgres_analysis::register(&ANALYSIS_HOOKS);
        no_mistakes_core::codebase::rules::rule_set::install_postgres_for_test(&RULES);
    }
}

#[cfg(test)]
mod core_integration_tests;
#[cfg(test)]
mod graph_rules_tests;
#[cfg(test)]
mod sql_glob_rules_tests;
#[cfg(test)]
mod tests;
