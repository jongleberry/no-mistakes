use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{CatalogConflictTreatment, CatalogConflicts, RuleDef};
use anyhow::Result;
use no_mistakes_postgres_engine::catalog::RuntimeTablePatterns;
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog, SchemaState};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

mod bind;
mod cache;
mod findings;
mod gaps;
mod project;
mod replay;
mod report;
use cache::Projections;
use project::ProjectInput;
mod scope;
mod state;
mod types;
mod uncertainty;
use report::Reports;
pub(crate) use scope::is_shape_rule;
use scope::{applications, projection_scope, RuleInput};
pub use scope::{configure_catalog_supplement_plan, has_migration_scope};
use types::{Catalogs, Evidence, Projection, Scope};

mod inputs;
pub use inputs::{CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest};

pub fn catalog_checks(input: CatalogCheckInputs<'_>) -> Result<Option<CatalogCheckProjection>> {
    let CatalogCheckInputs {
        root,
        config,
        facts,
        files: _,
        sources,
        ref request,
    } = input;
    let runtime_tables = RuntimeTablePatterns::compile(&config.postgres_catalog.runtime_tables)?;
    if request.connection_env.is_none()
        && config.postgres_catalog.allow.is_empty()
        && applications(config).next().is_none()
    {
        return Ok(None);
    }
    let mut reports = report::new_reports(&config.postgres_catalog.allow)?;
    let severity = request
        .conflicts
        .unwrap_or(config.postgres_catalog.conflicts);
    let treatment = request
        .treatment
        .unwrap_or(config.postgres_catalog.conflict_treatment);
    let schema = config.postgres_catalog.schema.as_deref();
    let collect_gaps = applications(config).try_fold(false, |found, (_, rule)| {
        Ok::<_, anyhow::Error>(found || config.strict_schema_analysis(rule)?)
    })?;
    let live = project::observe_catalog(request.connection_env, schema)?;
    let project_input = ProjectInput {
        root,
        sources,
        schema,
        live: live.as_ref(),
        treatment,
        severity,
        collect_gaps,
    };
    let mut effective = config.clone();
    let mut alternate = config.clone();
    alternate
        .rules
        .iter_mut()
        .for_each(|rule| rule.enabled = false);
    let mut projections = Projections::with_runtime_tables(runtime_tables);
    let mut changed = false;
    let mut unresolved = BTreeSet::new();
    for (index, rule) in applications(config) {
        let mut options: RuleInput = rule.try_rule_options()?;
        let spec = crate::codebase::rules::catalog_rule::catalog_rule_spec(&rule.rule);
        let Some(selection) =
            projection_scope(&input, rule, &options, live.is_some(), &mut reports)?
        else {
            continue;
        };
        let mut scope = selection.scope;
        let strict_writes = selection.strict_writes;
        changed = true;
        if projections.omit_missing_supplement(&mut scope, &input, &mut reports)? {
            options.schema_catalog_path.clear();
            unbind_catalog(&mut effective.rules[index]);
            // SQL-only scanners can use their own migration history even
            // when a shared catalog projection has incomplete coverage.
            if !strict_writes && !options.uses_catalog(&rule.rule, false, true) {
                report::warn_without_catalog(&mut reports, rule, spec.warning_without_catalog);
                continue;
            }
        }
        if live.is_none() && scope.path.is_empty() && spec.requires_database {
            effective.rules[index].enabled = false;
            reports.skipped(&rule.rule);
            continue;
        }
        // A strict write scan needs replay gaps, but the scanner still
        // derives its table history from SQL when no supplement exists.
        let gaps_only = strict_writes && live.is_none() && scope.path.is_empty();
        if gaps_only {
            scope.migrations = options.write_migrations();
        }
        let replay_only = live.is_none() && scope.path.is_empty() && !scope.migrations.is_empty();
        let migrations = scope.migrations.clone();
        let patterns = gaps::migration_patterns(rule, live.is_some(), &scope);
        let selected = projections.prepare(scope, project_input, facts, &mut reports)?;
        gaps::collect(
            &input,
            rule,
            patterns.as_deref(),
            selected.as_deref(),
            &projections,
            &mut reports,
            &mut unresolved,
        )?;
        if gaps_only {
            continue;
        }
        let skip_warnings = reports.warnings.clone();
        let offline = bind::apply_projection(
            &mut effective.rules[index],
            &mut alternate.rules[index],
            rule,
            selected.as_deref(),
            &mut projections,
            &mut reports,
        );
        if replay_only {
            let replayed = selected.as_deref().map(|key| &*projections.primary[key]);
            if let Some(finding) = replay::finding(&input, rule, replayed, schema, &migrations)? {
                // The finding replaces the warning that only said the rule was skipped.
                if offline {
                    reports.warnings = skip_warnings;
                }
                unresolved.insert(finding);
            }
        }
        scope::report_projected_storage(
            &input,
            &effective.rules[index],
            &projections,
            &mut reports,
        )?;
    }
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
        unresolved: unresolved.into_iter().collect(),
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
