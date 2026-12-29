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

pub static CORE_RULES: PostgresRules = PostgresRules {
    validate,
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

pub fn finite_text_first_unknown_type<'a>(
    catalog: &'a SchemaCatalog,
    rule: &RuleDef,
) -> Option<&'a SchemaProvenance> {
    use no_mistakes_postgres_rules::finite_text_columns::{compile, first_unknown_type};
    rule.try_rule_options()
        .and_then(|options| compile(&options, None))
        .ok()
        .and_then(|compiled| first_unknown_type(catalog, &compiled))
}

pub fn table_shape_checks_column_types(rule: &RuleDef) -> bool {
    rule.try_rule_options::<no_mistakes_postgres_rules::table_shape::Options>()
        .is_ok_and(|options| options.checks_column_types())
}

pub fn lifecycle_first_unknown_type(
    catalog: &SchemaCatalog,
    rule: &RuleDef,
    selected: &dyn Fn(&str) -> bool,
) -> Option<String> {
    use no_mistakes_postgres_rules::status_with_lifecycle_timestamps::{
        compile_options, first_unknown_type,
    };
    rule.try_rule_options()
        .and_then(|options| compile_options(&options, None))
        .ok()
        .and_then(|compiled| first_unknown_type(catalog, &compiled, selected))
}

pub fn catalog_counts_trigger_functions_unresolved(
    catalog: &SchemaCatalog,
    rule: &RuleDef,
) -> bool {
    super::postgres_catalog_counts::trigger_functions_unresolved(catalog, rule)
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
