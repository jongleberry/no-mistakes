use super::{
    applications, bind, django, gaps, projection_scope, replay, report, scope, unbind_catalog,
    CatalogCheckInputs, CatalogCheckProjection, ProjectInput, Projections, Reports, Result,
    RuleInput, RuntimeTablePatterns,
};
use std::collections::BTreeSet;

pub(super) fn project_rules(
    input: CatalogCheckInputs<'_>,
    project_input: ProjectInput<'_>,
    mut reader: django::Reader,
    runtime_tables: RuntimeTablePatterns,
    mut reports: Reports,
) -> Result<Option<CatalogCheckProjection>> {
    let config = input.config;
    let facts = input.facts;
    let schema = project_input.schema;
    let live = project_input.live;
    let mut effective = config.clone();
    let mut alternate = config.clone();
    alternate
        .rules
        .iter_mut()
        .for_each(|rule| rule.enabled = false);
    let mut projections = Projections::with_runtime_tables(runtime_tables);
    let mut changed = false;
    let mut unresolved = BTreeSet::new();
    let mut skipped = Vec::new();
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
        if !reader.prepare(&input, rule, &mut scope, &mut projections, &mut reports)? {
            effective.rules[index].enabled = false;
            continue;
        }
        if rule.rule == "postgres-fk-index" {
            continue;
        }
        if projections.omit_missing_supplement(&mut scope, &input, &mut reports)? {
            options.schema_catalog_path.clear();
            unbind_catalog(&mut effective.rules[index]);
            if !strict_writes && !options.uses_catalog(&rule.rule, false, true) {
                report::warn_without_catalog(&mut reports, rule, spec.warning_without_catalog);
                continue;
            }
        }
        if live.is_none() && scope.path.is_empty() && spec.requires_database {
            effective.rules[index].enabled = false;
            skipped.push(rule);
            continue;
        }
        // A strict write scan needs replay gaps, but the scanner still
        // derives its table history from SQL when no supplement exists.
        let gaps_only = strict_writes && live.is_none() && scope.path.is_empty();
        if gaps_only && !django::configured(config, rule) {
            scope.migrations = options.write_migrations();
        }
        let migrations = replay::migrations(live.is_some(), &scope);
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
        let request = replay::Request {
            input: &input,
            rule,
            schema,
            migrations,
            replayed: selected.as_deref().map(|key| &*projections.primary[key]),
            before_skip: offline.then_some(skip_warnings),
        };
        replay::report(request, &mut reports, &mut unresolved)?;
        // Defer deduplication until we know which project scopes actually skipped.
        if offline && reports.warnings.remove(&Reports::skip_warning(&rule.rule)) {
            skipped.push(rule);
        }
        scope::report_projected_storage(
            &input,
            &effective.rules[index],
            &projections,
            &mut reports,
        )?;
    }
    django::explain_skips(&input, skipped, &mut reports);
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
        facts: facts
            .with_catalog_projections(
                &projections.partial,
                &projections.paths,
                projections.primary,
            )
            .with_django(reader.generated),
        alternate,
        warnings,
        errors,
        unresolved: unresolved.into_iter().collect(),
    }))
}
