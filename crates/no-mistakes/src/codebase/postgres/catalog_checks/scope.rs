use crate::config::v2::{postgres_root_prefix, schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use serde::Deserialize;
use std::path::Path;
pub(super) mod comment_evidence;
mod plan;
mod projection;
mod shape_rules;
mod unused;
pub(super) use comment_evidence::checks_column_comments;
pub use plan::configure_catalog_supplement_plan;
pub(super) use projection::projection_scope;
pub(crate) use shape_rules::is_shape_rule;
pub(super) use shape_rules::{consumed_categories, report_incomplete};

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RuleInput {
    pub(super) schema_catalog_path: String,
    use_schema_catalog: bool,
    views: Option<serde_yaml::Value>,
    key_column_map: Option<serde_yaml::Value>,
    id_key_pattern: Option<String>,
    fingerprint_name_pattern: Option<String>,
    partition_keys: String,
    relations: Option<serde_yaml::Value>,
    banned_shapes: Vec<String>,
    sql_include: Option<Vec<String>>,
    sql_include_locked: bool,
}

impl RuleInput {
    pub(super) fn write_migrations(&self) -> Vec<String> {
        crate::codebase::postgres::effective_sql_include(
            self.sql_include.as_deref().unwrap_or_default(),
            self.sql_include_locked,
        )
    }

    pub(super) fn uses_catalog(&self, rule: &str, live: bool, migrations: bool) -> bool {
        let supplied = live || !self.schema_catalog_path.trim().is_empty();
        match rule {
            // A saved catalog already holds its own facts; replay only fills in
            // for a configuration that has none.
            "postgres-idempotent-insert" => {
                migrations && self.schema_catalog_path.trim().is_empty()
            }
            rule if migrations && is_shape_rule(rule) => true,
            "postgres-redundant-index" => self.use_schema_catalog,
            "postgres-grouping-not-aggregation" | "postgres-lock-ordering" => {
                supplied || migrations
            }
            // These rules also have checks that work without a catalog.
            "postgres-column-check-constraints"
            | "postgres-generated-column-predicates"
            | "postgres-no-generated-column-writes" => supplied,
            "postgres-lock-written-rows-only" => supplied || migrations,
            "postgres-json-relation-ids" => {
                supplied
                    || migrations
                    || self
                        .key_column_map
                        .as_ref()
                        .and_then(serde_yaml::Value::as_mapping)
                        .is_some_and(|map| !map.is_empty())
                    || self.fingerprint_name_pattern.is_some()
            }
            "postgres-required-predicates" => {
                supplied
                    || self.partition_keys == "require"
                    || (migrations
                        && self
                            .relations
                            .as_ref()
                            .and_then(serde_yaml::Value::as_sequence)
                            .is_some_and(|relations| !relations.is_empty()))
            }
            "postgres-sql-shape-policy" => {
                let policy = &crate::codebase::rules::rule_set::postgres().sql_shape_policy;
                !self.schema_catalog_path.trim().is_empty()
                    || if migrations || live {
                        (policy.uses_schema_evidence)(&self.banned_shapes)
                    } else {
                        (policy.catalog_shapes_configured)(&self.banned_shapes)
                    }
            }
            "postgres-no-duplicate-keyed-lookups" => {
                migrations
                    || !self.schema_catalog_path.trim().is_empty()
                    || self.views.as_ref().is_some_and(|views| {
                        live || (views
                            .get("plain")
                            .and_then(serde_yaml::Value::as_sequence)
                            .is_none_or(Vec::is_empty)
                            && views
                                .get("materialized")
                                .and_then(serde_yaml::Value::as_sequence)
                                .is_none_or(Vec::is_empty))
                    })
            }
            _ => true,
        }
    }
}

pub(super) fn applications(config: &NoMistakesConfig) -> impl Iterator<Item = (usize, &RuleDef)> {
    config.rules.iter().enumerate().filter(|(_, rule)| {
        (super::super::SCHEMA_CATALOG_RULE_IDS.contains(&rule.rule.as_str())
            || (rule.rule == "postgres-fk-index" && super::django::configured(config, rule)))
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
        let hooks = crate::codebase::rules::rule_set::postgres();
        return if has_migration_scope(config, rule) {
            (hooks.lock_written_rows_only_uses_migration_evidence)(root, config, rule, files)
        } else {
            (hooks.lock_written_rows_only_requires_catalog)(root, config, rule, files)
        };
    }
    Ok(true)
}

pub(super) fn migration_scope(
    config: &NoMistakesConfig,
    rule: &RuleDef,
    input: &RuleInput,
) -> Vec<String> {
    use crate::codebase::rules::catalog_rule::{catalog_rule_spec, CatalogCoverageRequirement};
    let rule_selects_migrations = catalog_rule_spec(&rule.rule).coverage
        == CatalogCoverageRequirement::MigrationObjects
        && input
            .sql_include
            .as_ref()
            .is_some_and(|patterns| !patterns.is_empty());
    let mut patterns = if input.sql_include_locked
        || rule_selects_migrations
        || (rule.rule == "postgres-indexed-predicates"
            && config.postgres_catalog.sql_include.is_empty()
            && rule.projects.is_empty())
    {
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

/// The roots of the rule's projects that a glob cannot spell as they are.
fn escaped_roots(config: &NoMistakesConfig, rule: &RuleDef) -> Vec<String> {
    let projects = rule
        .projects
        .iter()
        .filter_map(|name| config.projects.get(name));
    projects
        .filter_map(|project| postgres_root_prefix(project.root.as_deref()))
        .filter(|root| no_mistakes_rule_kernel::paths::literal_path_glob(root) != *root)
        .map(str::to_owned)
        .collect()
}

pub fn has_migration_scope(config: &NoMistakesConfig, rule: &RuleDef) -> bool {
    let input: RuleInput = rule.try_rule_options().unwrap_or_default();
    !migration_scope(config, rule, &input).is_empty() || super::django::configured(config, rule)
}

pub(super) use projection::report_projected_storage;

#[cfg(test)]
mod tests;
