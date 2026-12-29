//! Core-backed implementations of `rule_set::PostgresRules` while PostgreSQL
//! rules are being moved out of `no-mistakes-core`.

use super::rule_set::{
    PostgresCatalogIncompleteWarnings, PostgresFilesystemRequest, PostgresGraphRequest,
    PostgresLockInventoryHooks, PostgresRules,
};
use super::validate_options::ValidationContext;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_postgres_engine::lock_inventory::LockInventoryReport;
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaProvenance};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MOVED_SCHEMA_RULE_IDS: &[&str] = &[
    super::POSTGRES_ARRAY_COLUMNS,
    super::POSTGRES_CATALOG_COUNTS,
    super::POSTGRES_COLUMN_CHECK_CONSTRAINTS,
    super::POSTGRES_COLUMN_NAMING,
    super::POSTGRES_COLUMN_REQUIRES_TRIGGER,
    super::POSTGRES_CONSTRAINT_VALIDATE,
    super::POSTGRES_DUPLICATE_FUNCTION_BODY,
    super::POSTGRES_FINITE_TEXT_COLUMNS,
    super::POSTGRES_FK_INDEX,
    super::POSTGRES_IDENTIFIER_LENGTH,
    super::POSTGRES_KEY_COLUMN_TYPES,
    super::POSTGRES_MATERIALIZED_VIEW_SHAPE,
    super::POSTGRES_NO_ADD_COLUMN,
    super::POSTGRES_OBJECT_NAMING,
    super::POSTGRES_POLYMORPHIC_TARGET,
    super::POSTGRES_REDUNDANT_INDEX,
    super::POSTGRES_RELATIONAL_STORAGE,
    super::POSTGRES_REQUIRE_FK_ON_DELETE,
    super::POSTGRES_REQUIRE_NAMED_CONSTRAINTS,
    super::POSTGRES_REQUIRED_COMMENTS,
    super::POSTGRES_STATUS_WITH_LIFECYCLE_TIMESTAMPS,
    super::POSTGRES_TABLE_SHAPE,
];

pub static CORE_RULES: PostgresRules = PostgresRules {
    validate: core_only_validate,
    run_filesystem,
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

pub fn require_standalone_lock_inventory(config: &NoMistakesConfig) -> Result<()> {
    super::postgres_lock_inventory::standalone_application(config).map(drop)
}

pub fn collect_lock_inventory(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<LockInventoryReport> {
    super::postgres_lock_inventory::inventory_with_files_sources_and_facts(
        root, config, files, sources, facts,
    )
}
