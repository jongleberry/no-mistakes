use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use serde_yaml::Value;
use std::path::{Path, PathBuf};

pub(super) fn application_requires_schema_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> bool {
    let options = &rule.options;
    let path = options
        .get("schemaCatalogPath")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match rule.rule.as_str() {
        "postgres-redundant-index" => {
            options.get("useSchemaCatalog").and_then(Value::as_bool) == Some(true)
        }
        "postgres-lock-ordering" | "postgres-column-check-constraints" => !path.is_empty(),
        "postgres-lock-written-rows-only" => {
            super::super::postgres_lock_written_rows_only::requires_schema_catalog(
                root, config, rule, files,
            )
            .unwrap_or(false)
        }
        "postgres-required-predicates" => {
            !path.trim().is_empty()
                || options.get("partitionKeys").and_then(Value::as_str) == Some("require")
        }
        "postgres-json-relation-ids" => {
            !path.trim().is_empty()
                || options
                    .get("keyColumnMap")
                    .and_then(Value::as_mapping)
                    .is_some_and(|map| !map.is_empty())
                || options
                    .get("fingerprintNamePattern")
                    .is_some_and(|pattern| !pattern.is_null())
        }
        "postgres-no-duplicate-keyed-lookups"
        | "postgres-grouping-not-aggregation"
        | "postgres-no-generated-column-writes" => !path.trim().is_empty(),
        "postgres-sql-shape-policy" => {
            super::super::postgres_sql_shape_policy::requires_schema_catalog(rule).unwrap_or(false)
        }
        id => crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS.contains(&id),
    }
}
