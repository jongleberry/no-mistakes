//! Core-backed implementations of `rule_set::PostgresRules` while PostgreSQL
//! rules are being moved out of `no-mistakes-core`.

use super::rule_set::{
    PostgresCatalogIncompleteWarnings, PostgresFilesystemRequest, PostgresGraphRequest,
    PostgresHeldClientHooks, PostgresLockInventoryHooks, PostgresRules,
    PostgresSqlShapePolicyHooks,
};
use super::validate_options::ValidationContext;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MOVED_RULE_IDS: &[&str] = &[
    super::POSTGRES_ARRAY_COLUMNS,
    super::POSTGRES_BOUNDED_STATEMENTS,
    super::POSTGRES_CATALOG_COUNTS,
    super::POSTGRES_COLUMN_CHECK_CONSTRAINTS,
    super::POSTGRES_COLUMN_NAMING,
    super::POSTGRES_COLUMN_REQUIRES_TRIGGER,
    super::POSTGRES_CONFLICT_ORDERING,
    super::POSTGRES_CONSTRAINT_VALIDATE,
    super::POSTGRES_DUPLICATE_FUNCTION_BODY,
    super::POSTGRES_EXPLAIN_WRITE_ROLLBACK,
    super::POSTGRES_EXPLICIT_COLUMNS,
    super::POSTGRES_FINITE_TEXT_COLUMNS,
    super::POSTGRES_FK_INDEX,
    super::POSTGRES_GENERATED_COLUMN_PREDICATES,
    super::POSTGRES_GROUPING_NOT_AGGREGATION,
    super::postgres_held_client::RULE_ID,
    super::POSTGRES_IDEMPOTENT_INSERT,
    super::POSTGRES_IDENTIFIER_LENGTH,
    super::POSTGRES_INDEXED_PREDICATES,
    super::POSTGRES_JSON_RELATION_IDS,
    super::POSTGRES_KEY_COLUMN_TYPES,
    super::POSTGRES_LOCK_INVENTORY,
    super::POSTGRES_LOCK_ORDERING,
    super::POSTGRES_LOCK_REASON,
    super::POSTGRES_LOCK_WRITTEN_ROWS_ONLY,
    super::POSTGRES_MATERIALIZED_VIEW_SHAPE,
    super::POSTGRES_NO_ADD_COLUMN,
    super::POSTGRES_NO_DUPLICATE_KEYED_LOOKUPS,
    super::POSTGRES_NO_GENERATED_COLUMN_WRITES,
    super::POSTGRES_NO_MUTABLE_SQL_REGISTRY,
    super::POSTGRES_NO_OFFSET,
    super::POSTGRES_NO_TEST_STATE_MUTATION,
    super::POSTGRES_NO_TRANSFORMED_UUID_PREDICATES,
    super::POSTGRES_NO_UNBOUNDED_SQL_IDENTIFIER,
    super::POSTGRES_OBJECT_NAMING,
    super::POSTGRES_POLYMORPHIC_TARGET,
    super::POSTGRES_REDUNDANT_INDEX,
    super::POSTGRES_RELATIONAL_STORAGE,
    super::POSTGRES_REQUIRE_FK_ON_DELETE,
    super::POSTGRES_REQUIRE_NAMED_CONSTRAINTS,
    super::POSTGRES_REQUIRE_QUERY_ANNOTATION,
    super::POSTGRES_REQUIRED_COMMENTS,
    super::POSTGRES_REQUIRED_PREDICATES,
    super::POSTGRES_SQL_FRAGMENT_ESCAPE,
    super::POSTGRES_SQL_SHAPE_POLICY,
    super::POSTGRES_SQL_STATEMENT_POLICY,
    super::POSTGRES_STATUS_WITH_LIFECYCLE_TIMESTAMPS,
    super::POSTGRES_TABLE_SHAPE,
];

pub static CORE_RULES: PostgresRules = PostgresRules {
    validate: core_only_validate,
    run_filesystem,
    run_diagnostics,
    run_graph,
    catalog_incomplete_warnings: PostgresCatalogIncompleteWarnings {
        finite_text_first_unknown_type: |_, _| None,
        table_shape_checks_column_types: |_| false,
        lifecycle_first_unknown_type: |_, _, _| None,
        catalog_counts_trigger_functions_unresolved: |_, _| false,
    },
    lock_inventory: PostgresLockInventoryHooks {
        require_standalone_application: |_| {
            anyhow::bail!("postgres-lock-inventory requires registered PostgreSQL rules")
        },
        collect_inventory: |_, _, _, _, _| {
            anyhow::bail!("postgres-lock-inventory requires registered PostgreSQL rules")
        },
    },
    sql_shape_policy: PostgresSqlShapePolicyHooks {
        requires_schema_catalog: super::postgres_sql_shape_policy::requires_schema_catalog,
        uses_schema_evidence: super::postgres_sql_shape_policy::uses_schema_evidence,
        catalog_shapes_configured: super::postgres_sql_shape_policy::catalog_shapes_configured,
        configure_embedded_profile: |_, _| {},
        run_prepared: |_, _, _, _, _| Ok(Vec::new()),
    },
    lock_written_rows_only_requires_catalog:
        super::postgres_lock_written_rows_only::requires_schema_catalog,
    lock_written_rows_only_uses_migration_evidence:
        super::postgres_lock_written_rows_only::uses_migration_evidence,
    empty_replay_finding: |_, _| Ok(None),
    test_state_mutation_matcher: |_, _| Ok(Box::new(|_, _| false)),
    benchmark_bounds: |_, _| 0,
    unanalyzable_schema_diagnostics: |_, _, _, _| Ok(AnalysisDiagnostics::default()),
    unanalyzable_schema_diagnostics_for_rule: |_, _, _, _, _| Ok(AnalysisDiagnostics::default()),
    undeclared_executors_check: super::postgres_undeclared_executors::check,
    explain_write_rollback_required_files:
        super::postgres_explain_write_rollback::fallback_required_files,
    held_client: PostgresHeldClientHooks {
        checkout_methods: super::postgres_held_client::fallback_checkout_methods,
        factory_end_groups: super::postgres_held_client::fallback_factory_end_groups,
    },
};

pub(crate) fn registered_fallback(
    _root: &Path,
    _config: &NoMistakesConfig,
    _files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn core_only_validate(
    rule: &RuleDef,
    _context: &ValidationContext<'_>,
) -> Option<Result<BTreeSet<String>>> {
    MOVED_RULE_IDS
        .contains(&rule.rule.as_str())
        .then(|| Ok(BTreeSet::new()))
}

pub fn run_filesystem(_request: PostgresFilesystemRequest<'_>) -> Option<Result<Vec<RuleFinding>>> {
    None
}

pub fn run_diagnostics(
    _request: PostgresFilesystemRequest<'_>,
) -> Option<Result<AnalysisDiagnostics>> {
    None
}

pub fn run_graph(
    _request: PostgresGraphRequest<'_>,
    _findings: &mut Vec<RuleFinding>,
    _advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    Ok(())
}
