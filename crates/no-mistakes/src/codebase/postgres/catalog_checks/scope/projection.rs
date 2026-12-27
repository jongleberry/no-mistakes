use super::RuleInput;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::path::Path;

use super::super::{CatalogCheckInputs, Reports, Scope};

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

pub(in crate::codebase::postgres::catalog_checks) struct Selection {
    pub(in crate::codebase::postgres::catalog_checks) scope: Scope,
    pub(in crate::codebase::postgres::catalog_checks) strict_writes: bool,
}

pub(in crate::codebase::postgres::catalog_checks) fn projection_scope(
    input: &CatalogCheckInputs<'_>,
    rule: &RuleDef,
    options: &RuleInput,
    live: bool,
    reports: &mut Reports,
) -> Result<Option<Selection>> {
    let root = input.root;
    let config = input.config;
    let migrations = super::migration_scope(config, rule, options);
    let strict_writes = rule.rule == "postgres-no-generated-column-writes"
        && !migrations.is_empty()
        && config.strict_schema_analysis(rule)?;
    if (!strict_writes && !options.uses_catalog(&rule.rule, live, !migrations.is_empty()))
        || (!live && !super::needs_saved_catalog(root, config, rule, input.files)?)
    {
        if options.schema_catalog_path.trim().is_empty() {
            let spec = crate::codebase::rules::catalog_rule::catalog_rule_spec(&rule.rule);
            super::super::report::warn_without_catalog(reports, rule, spec.warning_without_catalog);
        } else if !live
            && rule.rule == "postgres-lock-written-rows-only"
            && selects_saved_catalog(root, config, rule, options.schema_catalog_path.trim())?
        {
            options.warn_unused_path(
                rule,
                reports,
                "no embedded lock checks apply to the selected files",
            );
        }
        return Ok(None);
    }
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
        if saved_catalog_only(input, rule, &path, migrations.is_empty(), reports)? {
            options.check_saved_path(rule, reports);
            return Ok(None);
        }
    }
    Ok(Some(Selection {
        scope: Scope {
            migrations,
            escaped_roots: super::escaped_roots(config, rule),
            path,
            shape,
        },
        strict_writes,
    }))
}

// A saved catalog without replay is already in the prepared facts. It
// bypasses projection, so report storage gaps before returning to the caller.
fn saved_catalog_only(
    input: &CatalogCheckInputs<'_>,
    rule: &RuleDef,
    path: &str,
    without_migrations: bool,
    reports: &mut Reports,
) -> Result<bool> {
    if path.is_empty() || !without_migrations {
        return Ok(false);
    }
    input.facts.validate_saved_catalog_version(path)?;
    if rule.rule == "postgres-status-with-lifecycle-timestamps" {
        if let Ok(catalog) = input.facts.postgres_schema_catalog(path) {
            report_lifecycle_storage(|_| true, catalog, rule, reports);
        }
    }
    Ok(true)
}

pub(in crate::codebase::postgres::catalog_checks) fn report_projected_storage(
    input: &CatalogCheckInputs<'_>,
    rule: &RuleDef,
    projections: &super::super::Projections,
    reports: &mut Reports,
) -> Result<()> {
    if !rule.enabled || rule.rule != "postgres-status-with-lifecycle-timestamps" {
        return Ok(());
    }
    let options: RuleInput = rule.try_rule_options()?;
    if let Some(catalog) = projections.primary.get(&options.schema_catalog_path) {
        let filter = crate::codebase::rules::path_filter::RulePathFilter::new(
            input.root,
            input.config,
            rule,
        )?;
        report_lifecycle_storage(
            |table| {
                catalog
                    .migration_object_location(&format!("table:{table}"))
                    .is_none_or(|origin| filter.is_match(Path::new(&origin.file)))
            },
            catalog,
            rule,
            reports,
        );
    }
    Ok(())
}

fn report_lifecycle_storage(
    selected: impl Fn(&str) -> bool,
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &RuleDef,
    reports: &mut Reports,
) {
    use no_mistakes_postgres_rules::status_with_lifecycle_timestamps::{
        compile_options, first_unknown_type,
    };
    if let Some(warning) = rule
        .try_rule_options()
        .and_then(|options| compile_options(&options, None))
        .ok()
        .and_then(|compiled| first_unknown_type(catalog, &compiled, selected))
    {
        reports.warnings.insert(warning);
    }
}
