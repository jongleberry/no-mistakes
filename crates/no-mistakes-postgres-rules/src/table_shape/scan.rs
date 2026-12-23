use super::compile::{Banned, Compiled, Shape};
use super::RULE_ID;
use anyhow::{Context, Result};
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod duplicate_columns;
mod match_shape;
mod partitions;

pub fn evaluate_with_deferrals(
    compiled: Compiled,
    catalog: &SchemaCatalog,
    usage: Option<&SqlCatalogUsage>,
    deferred: impl Fn(&str),
) -> Result<Vec<RuleFinding>> {
    let gaps = super::usage::write_only_gaps(&compiled, catalog);
    let findings = if compiled.usage_active() {
        let usage = usage.context(
            "postgres-table-shape SQL usage: missing; pass SqlCatalogUsage when usage reporting is enabled",
        )?;
        super::usage::collect(&compiled, catalog, usage, gaps.is_empty())?
    } else {
        Vec::new()
    };
    let mut findings = scan(compiled, catalog, findings, deferred);
    findings.extend(gaps);
    Ok(findings)
}

fn scan(
    compiled: Compiled,
    catalog: &SchemaCatalog,
    mut findings: Vec<RuleFinding>,
    deferred: impl Fn(&str),
) -> Vec<RuleFinding> {
    let mut deferred_allowances = Vec::new();
    if compiled.report_duplicate_count_owners {
        let analysis = catalog.count_owners();
        findings.extend(analysis.findings.iter().map(|count| {
            report(
                &compiled.schema_catalog_path,
                &CatalogObjectRef::Column {
                    table: count.table.clone(),
                    column: count.column.clone(),
                },
                &format!(
                    "trigger {} on {} increments this column on insert, grouped by {}; view {} counts current rows for the same key. Review the overlap: deletes and key changes can make these counts diverge",
                    count.trigger, count.source, count.key, count.view
                ),
            )
        }));
        findings.extend(analysis.unanalyzable.iter().map(|(object, reason)| {
            report(
                &compiled.schema_catalog_path,
                object,
                &format!("count ownership is unanalyzable: {reason}"),
            )
        }));
    }
    for table in catalog.logical_tables() {
        let object = CatalogObjectRef::Table(table.name.clone());
        let mut deferred_type = false;
        if compiled.report_discriminant_triggers {
            findings.extend(catalog.discriminant_triggers(table).map(|trigger| {
                report(
                    &compiled.schema_catalog_path,
                    &CatalogObjectRef::Trigger {
                        table: table.name.clone(),
                        trigger: trigger.into(),
                    },
                    "trigger checks a parent discriminant with a single lookup; use a composite foreign key and a CHECK constraint where they preserve the same invariant",
                )
            }));
        }
        for shape in &compiled.shapes {
            let selection = match_shape::evaluate_match(shape, table, catalog);
            for detail in &selection.unanalyzable {
                findings.push(report(
                    &compiled.schema_catalog_path,
                    &object,
                    &shape_text(shape, detail),
                ));
            }
            if selection.matched
                && (!shape.match_default_only_range_partition
                    || catalog.shape_inventory_complete(Category::Partitions)
                    || partitions::selection(shape, table).is_some())
                && partitions::matches(
                    &mut findings,
                    &compiled.schema_catalog_path,
                    shape,
                    table,
                    &object,
                )
            {
                deferred_type |= super::check::check_shape(
                    &mut findings,
                    &compiled.schema_catalog_path,
                    table,
                    shape,
                    catalog,
                    &selection.captures,
                );
            }
        }
        if deferred_type {
            if let Some(origin) = catalog.migration_object_location(&object.to_string()) {
                deferred(&origin.file);
            }
            deferred_allowances.extend(
                compiled
                    .allow
                    .entry_objects()
                    .zip(compiled.allow.matching_objects([&object]))
                    .filter_map(|((index, _), matched)| matched.then_some(index)),
            );
        }
        for banned in &compiled.banned {
            if banned.pattern.is_match(&table.name) {
                findings.push(report(
                    &compiled.schema_catalog_path,
                    &object,
                    &banned_text(banned),
                ));
            }
        }
    }
    duplicate_columns::collect(
        &mut findings,
        &compiled.schema_catalog_path,
        &compiled.shapes,
        catalog,
    );
    if let Some(message) = compiled
        .message
        .filter(|message| !message.trim().is_empty())
    {
        for finding in &mut findings {
            finding.message = with_message(Some(&message), std::mem::take(&mut finding.message));
        }
    }
    compiled.allow.bind_catalog_columns(catalog).apply_with(
        &compiled.schema_catalog_path,
        findings,
        |finding| finding,
        |finding| finding,
        &deferred_allowances,
    )
}

fn matches_shape(shape: &Shape, table: &CatalogTable, catalog: &SchemaCatalog) -> bool {
    match_shape::evaluate_match(shape, table, catalog).matched
}

pub(super) fn report(path: &str, object: &CatalogObjectRef, text: &str) -> RuleFinding {
    catalog_finding(RULE_ID, path, object, text)
}

fn banned_text(banned: &Banned) -> String {
    format!(
        "table name matches banned pattern {}: {}",
        banned.source, banned.message
    )
}

pub(super) fn shape_text(shape: &Shape, text: &str) -> String {
    format!("(shape {}) {text}", shape.name)
}
