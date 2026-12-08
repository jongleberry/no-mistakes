use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{
    schema::{CatalogConflictTreatment, CatalogConflicts, RuleDef},
    NoMistakesConfig,
};
use anyhow::Result;
use no_mistakes_postgres_engine::catalog::supplement::{supplement_from_value, CatalogTreatment};
use no_mistakes_postgres_engine::{
    CatalogCoverage, OpaqueSchemaStatement, SchemaCatalog, SchemaState,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

mod bind;
mod cache;
mod project;
mod report;
use cache::Projections;
use project::ProjectInput;
mod scope;
mod state;
use report::Reports;
use scope::{applications, projection_scope, RuleInput};
pub use scope::{configure_catalog_supplement_plan, has_migration_scope};

mod inputs;
pub use inputs::{CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest};

type Catalogs = BTreeMap<String, Arc<SchemaCatalog>>;

struct Projection {
    source: Arc<SchemaCatalog>,
    unresolved_schema_gaps: Vec<OpaqueSchemaStatement>,
    fallback: Option<(Arc<SchemaCatalog>, Evidence)>,
    alternate: Option<(Arc<SchemaCatalog>, Evidence)>,
    evidence: Evidence,
}

#[derive(Clone, Copy)]
struct Evidence {
    columns_complete: bool,
    constraints_complete: bool,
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
        files,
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
    let mut schema_gap_findings = Vec::new();
    let mut changed = false;
    for (index, rule) in applications(config) {
        let options: RuleInput = rule.try_rule_options()?;
        let spec = crate::codebase::rules::catalog_rule::catalog_rule_spec(&rule.rule);
        if !options.uses_catalog(&rule.rule, live.is_some()) {
            if let Some(warning) = (spec.warning_without_catalog)(rule) {
                reports.warnings.insert(warning.into());
            }
            continue;
        }
        if live.is_none() && !scope::needs_saved_catalog(root, config, rule, files)? {
            continue;
        }
        let Some(scope) = projection_scope(root, config, rule, &options, live.is_some(), facts)?
        else {
            continue;
        };
        changed = true;
        if live.is_none() && scope.path.is_empty() && spec.requires_database {
            effective.rules[index].enabled = false;
            reports.skipped(&rule.rule);
            continue;
        }
        bind::warn_missing_function_inventory(
            rule,
            live.is_none() && scope.path.is_empty() && !scope.migrations.is_empty(),
            &mut reports,
        );
        let selected = projections.prepare(scope, project_input, facts, &mut reports)?;
        let analysis = config.effective_rule_analysis(rule)?;
        bind::apply_projection(
            &mut effective.rules[index],
            &mut alternate.rules[index],
            rule,
            bind::SchemaGapPolicy {
                unanalyzable: analysis.unanalyzable,
                findings: &mut schema_gap_findings,
            },
            selected.as_deref(),
            &mut projections,
            &mut reports,
        );
    }
    schema_gap_findings.sort();
    schema_gap_findings.dedup();
    let (warnings, errors) = reports.finish();
    if !changed && warnings.is_empty() && errors.is_empty() {
        return Ok(None);
    }
    let alternate = (!projections.alternate.is_empty()).then(|| {
        (
            alternate,
            facts.with_catalog_projections(
                &projections.alternate_partial,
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
        findings: schema_gap_findings,
    }))
}

fn bind_catalog(rule: &mut RuleDef, key: &str) {
    debug_assert!(!key.is_empty());
    rule.options["schemaCatalogPath"] = serde_yaml::Value::String(key.into());
}

fn unbind_catalog(rule: &mut RuleDef) {
    if let Some(options) = rule.options.as_mapping_mut() {
        options.remove("schemaCatalogPath");
    }
}

#[cfg(test)]
mod fixture_tests;
