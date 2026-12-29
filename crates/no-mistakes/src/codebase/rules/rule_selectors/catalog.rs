use crate::config::v2::schema::RuleOptions as Value;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use std::path::{Path, PathBuf};

pub(super) fn application_requires_schema_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> bool {
    use crate::codebase::rules::catalog_rule::{catalog_rule_spec, CatalogCoverageRequirement};

    if crate::codebase::postgres::is_shape_rule(&rule.rule)
        && crate::codebase::postgres::has_migration_scope(config, rule)
    {
        return false;
    }
    let options = &rule.options;
    let path = options
        .get("schemaCatalogPath")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if catalog_rule_spec(&rule.rule).coverage == CatalogCoverageRequirement::MigrationObjects
        && crate::codebase::postgres::has_migration_scope(config, rule)
    {
        let path = path.trim();
        return !path.is_empty()
            && super::super::path_filter::RulePathFilter::matches_path(root, config, rule, path)
                .unwrap_or(false);
    }
    match rule.rule.as_str() {
        "postgres-redundant-index" => {
            !path.trim().is_empty()
                && options.get("useSchemaCatalog").and_then(Value::as_bool) == Some(true)
        }
        "postgres-column-check-constraints" => !path.is_empty(),
        "postgres-lock-written-rows-only" => (super::super::rule_set::postgres()
            .lock_written_rows_only_requires_catalog)(
            root, config, rule, files
        )
        .unwrap_or(false),
        "postgres-generated-column-predicates" => {
            !path.trim().is_empty()
                || options
                    .get("schemaCatalogPaths")
                    .and_then(Value::as_sequence)
                    .is_some_and(|paths| paths.len() != 0)
        }
        "postgres-bounded-statements"
        | "postgres-conflict-ordering"
        | "postgres-explicit-columns"
        | "postgres-grouping-not-aggregation"
        | "postgres-idempotent-insert"
        | "postgres-json-relation-ids"
        | "postgres-lock-ordering"
        | "postgres-no-duplicate-keyed-lookups"
        | "postgres-indexed-predicates"
        | "postgres-no-transformed-uuid-predicates"
        | "postgres-required-predicates"
        | "postgres-no-generated-column-writes" => !path.trim().is_empty(),
        "postgres-sql-shape-policy" => {
            !path.trim().is_empty()
                && (super::super::rule_set::postgres()
                    .sql_shape_policy
                    .requires_schema_catalog)(rule)
                .unwrap_or(false)
        }
        id => crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS.contains(&id),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "catalog_tests.rs"]
mod catalog_tests;
