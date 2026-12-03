use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use serde_yaml::Value;
use std::path::Path;

pub(super) fn application_requires_schema_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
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
            !path.is_empty()
                && !sql_only_scope(config, rule)
                && super::super::path_filter::RulePathFilter::matches_path(root, config, rule, path)
                    .unwrap_or(false)
                && super::super::postgres_lock_written_rows_only::embedded_checks_enabled_for(rule)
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
        "postgres-no-duplicate-keyed-lookups" | "postgres-grouping-not-aggregation" => {
            !path.trim().is_empty()
        }
        "postgres-sql-shape-policy" => {
            super::super::postgres_sql_shape_policy::requires_schema_catalog(rule).unwrap_or(false)
        }
        id => crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS.contains(&id),
    }
}

fn sql_only_scope(config: &NoMistakesConfig, rule: &RuleDef) -> bool {
    sql_only_include(&rule.include)
        || (!rule.applies_to_repository()
            && !rule.projects.is_empty()
            && rule
                .projects
                .iter()
                .filter_map(|name| config.projects.get(name))
                .all(|project| sql_only_include(&project.include)))
}

fn sql_only_include(include: &[String]) -> bool {
    !include.is_empty()
        && include.iter().all(|pattern| {
            pattern
                .rsplit_once('.')
                .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("sql"))
        })
}
