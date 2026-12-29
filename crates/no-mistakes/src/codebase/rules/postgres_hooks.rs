//! Core-backed implementations of `rule_set::PostgresRules` while PostgreSQL
//! rules are being moved out of `no-mistakes-core`.

use super::rule_set::{
    PostgresCatalogIncompleteWarnings, PostgresFilesystemRequest, PostgresGraphRequest,
    PostgresLockInventoryHooks, PostgresPathMatcher, PostgresRules,
};
use super::validate_options::ValidationContext;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_postgres_engine::lock_inventory::LockInventoryReport;
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaProvenance};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MOVED_SCHEMA_RULE_IDS: &[&str] = &[
    super::POSTGRES_ARRAY_COLUMNS,
    super::POSTGRES_CATALOG_COUNTS,
    super::POSTGRES_COLUMN_CHECK_CONSTRAINTS,
    super::POSTGRES_COLUMN_NAMING,
    super::POSTGRES_COLUMN_REQUIRES_TRIGGER,
    super::POSTGRES_CONFLICT_ORDERING,
    super::POSTGRES_CONSTRAINT_VALIDATE,
    super::POSTGRES_DUPLICATE_FUNCTION_BODY,
    super::POSTGRES_FINITE_TEXT_COLUMNS,
    super::POSTGRES_FK_INDEX,
    super::POSTGRES_GENERATED_COLUMN_PREDICATES,
    super::POSTGRES_GROUPING_NOT_AGGREGATION,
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
    super::POSTGRES_NO_OFFSET,
    super::POSTGRES_NO_TEST_STATE_MUTATION,
    super::POSTGRES_OBJECT_NAMING,
    super::POSTGRES_POLYMORPHIC_TARGET,
    super::POSTGRES_REDUNDANT_INDEX,
    super::POSTGRES_RELATIONAL_STORAGE,
    super::POSTGRES_REQUIRE_FK_ON_DELETE,
    super::POSTGRES_REQUIRE_NAMED_CONSTRAINTS,
    super::POSTGRES_REQUIRE_QUERY_ANNOTATION,
    super::POSTGRES_REQUIRED_COMMENTS,
    super::POSTGRES_STATUS_WITH_LIFECYCLE_TIMESTAMPS,
    super::POSTGRES_TABLE_SHAPE,
];

pub static CORE_RULES: PostgresRules = PostgresRules {
    validate: core_only_validate,
    run_filesystem,
    run_diagnostics,
    run_graph,
    catalog_incomplete_warnings: PostgresCatalogIncompleteWarnings {
        finite_text_first_unknown_type,
        table_shape_checks_column_types,
        lifecycle_first_unknown_type,
        catalog_counts_trigger_functions_unresolved,
    },
    lock_inventory: PostgresLockInventoryHooks {
        require_standalone_application: require_standalone_lock_inventory,
        collect_inventory: collect_lock_inventory,
    },
    lock_written_rows_only_requires_catalog,
    lock_written_rows_only_uses_migration_evidence,
    test_state_mutation_matcher,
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
    context: &ValidationContext<'_>,
) -> Option<Result<BTreeSet<String>>> {
    validate(rule, context).or_else(|| {
        MOVED_SCHEMA_RULE_IDS
            .contains(&rule.rule.as_str())
            .then(|| Ok(BTreeSet::new()))
    })
}

pub fn validate(
    rule: &RuleDef,
    context: &ValidationContext<'_>,
) -> Option<Result<BTreeSet<String>>> {
    super::validate_options::validate_postgres_rule(rule, context)
}

pub fn run_filesystem(request: PostgresFilesystemRequest<'_>) -> Option<Result<Vec<RuleFinding>>> {
    super::filesystem_dispatch::run_postgres(request)
}

pub fn run_diagnostics(
    request: PostgresFilesystemRequest<'_>,
) -> Option<Result<AnalysisDiagnostics>> {
    if request.rule_id == super::POSTGRES_EXPLAIN_WRITE_ROLLBACK {
        return Some(
            super::postgres_explain_write_rollback::diagnostics_with_files_sources_and_facts(
                request.root,
                request.config,
                request.files,
                request.sources,
                request.facts,
                request.defer_suppression,
            ),
        );
    }
    None
}

pub fn run_graph(
    request: PostgresGraphRequest<'_>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    super::run::collect_postgres_graph_rules(request, findings, advisories)
}

fn finite_text_first_unknown_type<'a>(
    _catalog: &'a SchemaCatalog,
    _rule: &RuleDef,
) -> Option<&'a SchemaProvenance> {
    None
}

fn table_shape_checks_column_types(_rule: &RuleDef) -> bool {
    false
}

fn lifecycle_first_unknown_type(
    _catalog: &SchemaCatalog,
    _rule: &RuleDef,
    _selected: &dyn Fn(&str) -> bool,
) -> Option<String> {
    None
}

fn catalog_counts_trigger_functions_unresolved(_catalog: &SchemaCatalog, _rule: &RuleDef) -> bool {
    false
}

fn require_standalone_lock_inventory(_config: &NoMistakesConfig) -> Result<()> {
    anyhow::bail!("postgres-lock-inventory requires registered PostgreSQL rules")
}

fn collect_lock_inventory(
    _root: &Path,
    _config: &NoMistakesConfig,
    _files: &[PathBuf],
    _sources: &SourceStore,
    _facts: &CheckFactMap,
) -> Result<LockInventoryReport> {
    anyhow::bail!("postgres-lock-inventory requires registered PostgreSQL rules")
}

fn lock_written_rows_only_requires_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> Result<bool> {
    super::postgres_lock_written_rows_only::requires_schema_catalog(root, config, rule, files)
}

fn lock_written_rows_only_uses_migration_evidence(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> Result<bool> {
    super::postgres_lock_written_rows_only::uses_migration_evidence(root, config, rule, files)
}

fn test_state_mutation_matcher(_rule: &RuleDef, _allow_rust: bool) -> Result<PostgresPathMatcher> {
    Ok(Box::new(|_, _| false))
}
