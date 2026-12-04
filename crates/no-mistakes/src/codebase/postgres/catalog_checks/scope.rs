use super::Scope;
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use serde::Deserialize;
use std::path::Path;
mod plan;
pub use plan::configure_catalog_supplement_plan;

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RuleInput {
    pub(super) schema_catalog_path: String,
    use_schema_catalog: bool,
    views: Option<serde_yaml::Value>,
    key_column_map: Option<serde_yaml::Value>,
    fingerprint_name_pattern: Option<String>,
    partition_keys: String,
    banned_shapes: Vec<String>,
    sql_include: Option<Vec<String>>,
    sql_include_locked: bool,
}

impl RuleInput {
    pub(super) fn can_check_predicates_without_catalog(&self, rule: &str) -> bool {
        rule == "postgres-required-predicates" && self.partition_keys != "require"
    }

    pub(super) fn uses_catalog(&self, rule: &str, live: bool) -> bool {
        match rule {
            "postgres-redundant-index" => self.use_schema_catalog,
            // These rules also have checks that work without a catalog.
            "postgres-column-check-constraints"
            | "postgres-lock-ordering"
            | "postgres-lock-written-rows-only" => {
                live || !self.schema_catalog_path.trim().is_empty()
            }
            "postgres-json-relation-ids" => {
                live || !self.schema_catalog_path.trim().is_empty()
                    || self
                        .key_column_map
                        .as_ref()
                        .and_then(serde_yaml::Value::as_mapping)
                        .is_some_and(|map| !map.is_empty())
                    || self.fingerprint_name_pattern.is_some()
            }
            "postgres-required-predicates" => {
                live || !self.schema_catalog_path.trim().is_empty()
                    || self.partition_keys == "require"
            }
            "postgres-sql-shape-policy" => {
                !self.schema_catalog_path.trim().is_empty()
                    || crate::codebase::rules::postgres_sql_shape_policy::catalog_shapes_configured(
                        &self.banned_shapes,
                    )
            }
            "postgres-no-duplicate-keyed-lookups" => {
                !self.schema_catalog_path.trim().is_empty() || (live && self.views.is_some())
            }
            _ => true,
        }
    }
}

pub(super) fn applications(config: &NoMistakesConfig) -> impl Iterator<Item = (usize, &RuleDef)> {
    config.rules.iter().enumerate().filter(|(_, rule)| {
        super::super::SCHEMA_CATALOG_RULE_IDS.contains(&rule.rule.as_str())
            && rule.enabled
            && config.rule_has_effective_target(rule)
    })
}

pub(super) fn needs_saved_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[std::path::PathBuf],
) -> Result<bool> {
    if rule.rule == "postgres-lock-written-rows-only" {
        return crate::codebase::rules::postgres_lock_written_rows_only::requires_schema_catalog(
            root, config, rule, files,
        );
    }
    Ok(true)
}

pub(super) fn selects_saved_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    path: &str,
) -> Result<bool> {
    // Query rules may scope the SQL files independently of their catalog evidence.
    if !matches!(
        rule.rule.as_str(),
        "postgres-array-columns"
            | "postgres-catalog-counts"
            | "postgres-column-check-constraints"
            | "postgres-column-naming"
            | "postgres-column-requires-trigger"
            | "postgres-duplicate-function-body"
            | "postgres-finite-text-columns"
            | "postgres-key-column-types"
            | "postgres-lock-written-rows-only"
            | "postgres-materialized-view-shape"
            | "postgres-object-naming"
            | "postgres-polymorphic-target"
            | "postgres-redundant-index"
            | "postgres-relational-storage"
            | "postgres-required-comments"
            | "postgres-status-with-lifecycle-timestamps"
            | "postgres-table-shape"
    ) {
        return Ok(true);
    }
    crate::codebase::rules::path_filter::RulePathFilter::matches_path(root, config, rule, path)
}

pub(super) fn migration_scope(
    config: &NoMistakesConfig,
    rule: &RuleDef,
    input: &RuleInput,
) -> Vec<String> {
    let mut patterns = if input.sql_include_locked {
        input.sql_include.clone().unwrap_or_default()
    } else {
        let scopes = rule
            .projects
            .iter()
            .filter_map(|name| config.projects.get(name))
            .filter_map(|project| {
                project
                    .postgres
                    .as_ref()
                    .map(|postgres| (project.root.as_deref(), postgres))
            });
        if scopes.clone().next().is_none() {
            config.postgres_catalog.sql_include.clone()
        } else {
            scopes
                .flat_map(|(root, postgres)| {
                    postgres.sql_include.iter().map(move |pattern| {
                        crate::config::v2::postgres_project_pattern(root, pattern)
                    })
                })
                .collect()
        }
    };
    patterns.sort();
    patterns.dedup();
    patterns
}

pub(super) fn requires_database(rule: &str) -> bool {
    matches!(
        rule,
        "postgres-conflict-ordering"
            | "postgres-lock-ordering"
            | "postgres-lock-written-rows-only"
            | "postgres-redundant-index"
            | "postgres-column-requires-trigger"
            | "postgres-materialized-view-shape"
            | "postgres-duplicate-function-body"
            | "postgres-catalog-counts"
    )
}

// These checks judge only columns of tables that are present in the projection.
pub(super) fn local_column_rule(rule: &RuleDef) -> bool {
    rule.rule == "postgres-column-naming" && rule.options.get("foreignKeys").is_none()
}

pub(super) fn requires_database_indexes(rule: &str) -> bool {
    matches!(
        rule,
        "postgres-conflict-ordering" | "postgres-lock-ordering" | "postgres-redundant-index"
    )
}

pub(super) fn projection_scope(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    options: &RuleInput,
    live: bool,
    facts: &CheckFactMap,
) -> Result<Option<Scope>> {
    let migrations = migration_scope(config, rule, options);
    let path = options.schema_catalog_path.trim().to_owned();
    if !live && !path.is_empty() {
        if !selects_saved_catalog(root, config, rule, &path)? {
            return Ok(None);
        }
        if migrations.is_empty() {
            facts.validate_saved_catalog_version(&path)?;
            return Ok(None);
        }
    }
    Ok(Some(Scope { migrations, path }))
}
