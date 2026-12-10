use super::RuleInput;
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::path::Path;

use super::super::Scope;

fn selects_saved_catalog(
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

pub(in crate::codebase::postgres::catalog_checks) fn projection_scope(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    options: &RuleInput,
    migrations: Vec<String>,
    live: bool,
    facts: &CheckFactMap,
) -> Result<Option<Scope>> {
    let mut path = options.schema_catalog_path.trim().to_owned();
    let shape = super::is_shape_rule(&rule.rule) && !migrations.is_empty();
    if !live && !path.is_empty() {
        if !selects_saved_catalog(root, config, rule, &path)? {
            if !shape
                && (!crate::codebase::rules::catalog_rule::uses_migration_objects(&rule.rule)
                    || migrations.is_empty())
            {
                return Ok(None);
            }
            path.clear();
        }
        if !path.is_empty() && migrations.is_empty() {
            facts.validate_saved_catalog_version(&path)?;
            return Ok(None);
        }
    }
    Ok(Some(Scope {
        migrations,
        path,
        shape,
    }))
}
