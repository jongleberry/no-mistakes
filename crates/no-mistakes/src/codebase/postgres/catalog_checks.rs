use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{
    schema::{CatalogConflictTreatment, CatalogConflicts, RuleDef},
    NoMistakesConfig,
};
use anyhow::Result;
use no_mistakes_postgres_engine::catalog::supplement::{
    supplement_from_file, supplement_from_value, CatalogTreatment,
};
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

pub struct CatalogCheckRequest<'a> {
    pub connection_env: Option<&'a str>,
    pub conflicts: Option<CatalogConflicts>,
    pub treatment: Option<CatalogConflictTreatment>,
}

pub struct CatalogCheckInputs<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub facts: &'a CheckFactMap,
    pub sources: &'a SourceStore,
    pub request: CatalogCheckRequest<'a>,
}

pub struct CatalogCheckProjection {
    pub config: NoMistakesConfig,
    pub facts: CheckFactMap,
    pub alternate: Option<(NoMistakesConfig, CheckFactMap)>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

type Catalogs = BTreeMap<String, Arc<SchemaCatalog>>;

struct Projection {
    source: Arc<SchemaCatalog>,
    alternate: Option<Arc<SchemaCatalog>>,
    evidence: Evidence,
}

#[derive(Clone, Copy)]
struct Evidence {
    columns_complete: bool,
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
    let live_schema = schema.unwrap_or("public");
    let live = request
        .connection_env
        .map(|connection_env| {
            crate::postgres_catalog::generate(&crate::postgres_catalog::PostgresCatalogOptions {
                connection_env: connection_env.into(),
                schema: live_schema.into(),
                coverage: Default::default(),
                search_path_schemas: Vec::new(),
                current_database: None,
            })
        })
        .transpose()?;
    let project_input = ProjectInput {
        root,
        sources,
        schema,
        live_schema,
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
            continue;
        }
        let migrations = migration_scope(config, rule);
        let path = options.schema_catalog_path.trim().to_owned();
        if live.is_none() && migrations.is_empty() && !path.is_empty() {
            continue;
        }
        changed = true;
        if live.is_none() && path.is_empty() && requires_database(&rule.rule) {
            effective.rules[index].enabled = false;
            reports.skipped(&rule.rule);
            continue;
        }
        let scope = Scope { migrations, path };
        let selected = projections.prepare(scope, project_input, facts, &mut reports)?;
        let Some(key) = selected.filter(|key| projections.can_bind(key, rule)) else {
            effective.rules[index].enabled = false;
            reports.skipped(&rule.rule);
            continue;
        };
        bind_catalog(&mut effective.rules[index], &key);
        if projections.alternate.contains_key(&key) {
            alternate.rules[index].enabled = true;
            bind_catalog(&mut alternate.rules[index], &key);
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

fn bind_catalog(rule: &mut RuleDef, key: &str) {
    rule.options["schemaCatalogPath"] = serde_yaml::Value::String(key.into());
}

#[cfg(test)]
mod fixture_tests;
