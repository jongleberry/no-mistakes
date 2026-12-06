use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{
    schema::{CatalogConflictTreatment, CatalogConflicts, RuleDef},
    NoMistakesConfig,
};
use anyhow::Result;
use no_mistakes_postgres_engine::catalog::supplement::{supplement_from_value, CatalogTreatment};
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog, SchemaState};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

mod cache;
mod project;
mod report;
use cache::Projections;
use project::ProjectInput;
mod scope;
mod state;
use report::Reports;
pub use scope::configure_catalog_supplement_plan;
use scope::{applications, migration_scope, requires_database, RuleInput};

mod inputs;
pub use inputs::{CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest};

type Catalogs = BTreeMap<String, Arc<SchemaCatalog>>;

struct Projection {
    source: Arc<SchemaCatalog>,
    alternate: Option<(Arc<SchemaCatalog>, Evidence)>,
    evidence: Evidence,
}

#[derive(Clone, Copy)]
struct Evidence {
    columns_complete: bool,
    partitions_complete: bool,
    supplemental_keys_complete: bool,
    database_indexes_complete: bool,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Scope {
    migrations: Vec<String>,
    path: String,
}

pub fn catalog_checks(input: CatalogCheckInputs<'_>) -> Result<Option<CatalogCheckProjection>> {
    let CatalogCheckInputs {
        root,
        config,
        facts,
        sources,
        request,
    } = input;
    if request.connection_env.is_none()
        && config.postgres_catalog.allow.is_empty()
        && applications(config).next().is_none()
    {
        return Ok(None);
    }
    let mut reports = Reports::new(&config.postgres_catalog.allow)?;
    let severity = request
        .conflicts
        .unwrap_or(config.postgres_catalog.conflicts);
    let treatment = request
        .treatment
        .unwrap_or(config.postgres_catalog.conflict_treatment);
    let schema = config.postgres_catalog.schema.as_deref();
    let live = project::observe_catalog(request.connection_env, schema)?;
    let project_input = ProjectInput {
        root,
        sources,
        schema,
        live: live.as_ref(),
        treatment,
        severity,
    };
    let mut effective = config.clone();
    let mut alternate = config.clone();
    alternate
        .rules
        .iter_mut()
        .for_each(|rule| rule.enabled = false);
    let mut projections = Projections::default();
    let mut changed = false;
    for (index, rule) in applications(config) {
        let options: RuleInput = rule.try_rule_options()?;
        if !options.uses_catalog(&rule.rule, live.is_some()) {
            if cache::missing_lock_rewrite_evidence(rule) {
                reports.warnings.insert("postgres-lock-written-rows-only skipped enabled rewrite checks because PostgreSQL row-security evidence is unavailable; supply --connection-env or schemaCatalogPath".into());
            }
            continue;
        }
        let Some(scope) = projection_scope(root, config, rule, &options, live.is_some(), facts)?
        else {
            continue;
        };
        changed = true;
        if live.is_none() && scope.path.is_empty() && requires_database(&rule.rule) {
            effective.rules[index].enabled = false;
            reports.skipped(&rule.rule);
            continue;
        }
        cache::warn_missing_function_inventory(
            rule,
            live.is_none() && scope.path.is_empty() && !scope.migrations.is_empty(),
            &mut reports,
        );
        let selected = projections.prepare(scope, project_input, facts, &mut reports)?;
        let primary_key = selected
            .as_ref()
            .filter(|key| projections.can_bind(key, rule));
        let alternate_key = selected
            .as_ref()
            .filter(|key| projections.can_bind_alternate(key, rule));
        if let Some(key) = primary_key {
            bind_catalog(&mut effective.rules[index], key);
            projections.report_partial_evidence(key, rule, &mut reports);
        } else if cache::retain_syntax_shapes(&mut effective.rules[index]) {
            reports.warnings.insert("postgres-sql-shape-policy skipped catalog-dependent shapes because PostgreSQL evidence is unavailable".into());
        } else if options.can_check_predicates_without_catalog(&rule.rule) {
            effective.rules[index].options["schemaCatalogPath"] =
                serde_yaml::Value::String(String::new());
            reports.warnings.insert("postgres-required-predicates used explicit requirements because PostgreSQL catalog evidence is unavailable".into());
        } else {
            effective.rules[index].enabled = false;
            if alternate_key.is_none() {
                reports.skipped(&rule.rule);
            }
        }
        if let Some(key) = alternate_key {
            alternate.rules[index].enabled = true;
            bind_catalog(&mut alternate.rules[index], key);
        }
    }
    let (warnings, errors) = reports.finish();
    if !changed && warnings.is_empty() && errors.is_empty() {
        return Ok(None);
    }
    let alternate = (!projections.alternate.is_empty()).then(|| {
        (
            alternate,
            facts.with_catalog_projections(
                &projections.partial,
                &projections.paths,
                projections.alternate,
            ),
        )
    });
    Ok(Some(CatalogCheckProjection {
        config: effective,
        facts: facts.with_catalog_projections(
            &projections.partial,
            &projections.paths,
            projections.primary,
        ),
        alternate,
        warnings,
        errors,
    }))
}

fn projection_scope(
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
        if !scope::selects_saved_catalog(root, config, rule, &path)? {
            return Ok(None);
        }
        if migrations.is_empty() {
            facts.validate_saved_catalog_version(&path)?;
            return Ok(None);
        }
    }
    Ok(Some(Scope { migrations, path }))
}

fn bind_catalog(rule: &mut RuleDef, key: &str) {
    rule.options["schemaCatalogPath"] = serde_yaml::Value::String(key.into());
}

#[cfg(test)]
mod fixture_tests;
