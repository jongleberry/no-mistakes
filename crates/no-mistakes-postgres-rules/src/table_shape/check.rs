use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
mod alternatives;
mod generated;
mod keys;
mod named;
mod pk;
mod properties;
use properties::trigger_covers;

use super::compile::{ColumnTarget, RequiredColumn, Shape};
use super::expr::is_generated_column;
use super::scan::{report, shape_text};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogObjectRef, CatalogTable, SchemaCatalog};
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Captures;

pub(super) struct CheckContext<'a> {
    pub(super) path: &'a str,
    pub(super) table: &'a CatalogTable,
    pub(super) shape: &'a Shape,
    pub(super) catalog: &'a SchemaCatalog,
    pub(super) object: &'a CatalogObjectRef,
}

pub(super) fn check_shape(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    table: &CatalogTable,
    shape: &Shape,
    catalog: &SchemaCatalog,
    captures: &[Captures<'_>],
) -> bool {
    let object = CatalogObjectRef::Table(table.name.clone());
    let ctx = CheckContext {
        path,
        table,
        shape,
        catalog,
        object: &object,
    };
    let mut deferred_type = false;
    pk::check_comment(findings, &ctx);
    for column in shape
        .columns
        .iter()
        .filter(|_| catalog.shape_category_known(&table.name, Category::Columns))
    {
        deferred_type |= check_required_column(findings, &ctx, column, captures);
    }
    for forbidden in &shape.forbidden {
        if table.columns.iter().any(|column| {
            column.name == *forbidden
                && (!shape.stored_columns_only || !is_generated_column(column))
        }) {
            findings.push(report(
                path,
                &object,
                &shape_text(shape, &format!("forbidden column {forbidden}")),
            ));
        }
    }
    for trigger in shape
        .triggers
        .iter()
        .filter(|_| catalog.shape_category_known(&table.name, Category::Triggers))
    {
        if !table
            .triggers
            .iter()
            .any(|existing| trigger_covers(existing, trigger))
        {
            findings.push(report(
                path,
                &object,
                &shape_text(
                    shape,
                    &format!(
                        "no {} trigger executing {}()",
                        pk::trigger_label(trigger),
                        trigger.function
                    ),
                ),
            ));
        }
    }
    if !shape.primary_key_types.is_empty()
        && catalog.shape_category_known(&table.name, Category::Columns)
        && catalog.shape_primary_key_known(&table.name)
    {
        deferred_type |= pk::check_primary_key(findings, path, table, shape, catalog, &object);
    }
    deferred_type
}

fn check_required_column(
    findings: &mut Vec<RuleFinding>,
    ctx: &CheckContext<'_>,
    column: &RequiredColumn,
    captures: &[Captures<'_>],
) -> bool {
    match &column.target {
        ColumnTarget::Name(template) => {
            check_named_targets(findings, ctx, column, template, captures)
        }
        ColumnTarget::Names(templates) => {
            check_alternative_targets(findings, ctx, column, templates, captures)
        }
        ColumnTarget::Pattern { regex, source } => {
            check_pattern_target(findings, ctx, column, regex, source)
        }
    }
}

fn check_named_targets(
    findings: &mut Vec<RuleFinding>,
    ctx: &CheckContext<'_>,
    column: &RequiredColumn,
    template: &super::compile::NameTemplate,
    captures: &[Captures<'_>],
) -> bool {
    let mut seen = Vec::new();
    let mut deferred = false;
    for name in alternatives::expand_single(template, captures) {
        if seen.iter().any(|existing| existing == &name) {
            continue;
        }
        seen.push(name.clone());
        deferred |= named::check_named(findings, ctx, &name, column);
    }
    deferred
}

fn check_alternative_targets(
    findings: &mut Vec<RuleFinding>,
    ctx: &CheckContext<'_>,
    column: &RequiredColumn,
    templates: &[super::compile::NameTemplate],
    captures: &[Captures<'_>],
) -> bool {
    if column.foreign_key.is_some()
        && !ctx
            .catalog
            .shape_category_known(&ctx.table.name, Category::Constraints)
    {
        return false;
    }
    let mut seen = Vec::new();
    let mut deferred = false;
    for candidates in alternatives::expand_alternatives(templates, captures) {
        if seen.iter().any(|existing| existing == &candidates) {
            continue;
        }
        let missing = format!(
            "missing required column: one of {}{}",
            candidates.join(", "),
            keys::pattern_suffix(column)
        );
        deferred |= alternatives::check_matching(
            findings,
            ctx,
            column,
            |name| candidates.iter().any(|candidate| candidate == name),
            missing,
        );
        seen.push(candidates);
    }
    deferred
}

fn check_pattern_target(
    findings: &mut Vec<RuleFinding>,
    ctx: &CheckContext<'_>,
    column: &RequiredColumn,
    regex: &regex::Regex,
    source: &str,
) -> bool {
    if column.foreign_key.is_some()
        && !ctx
            .catalog
            .shape_category_known(&ctx.table.name, Category::Constraints)
    {
        return false;
    }
    let missing = format!("no column matches {source}{}", keys::pattern_suffix(column));
    alternatives::check_matching(findings, ctx, column, |name| regex.is_match(name), missing)
}
