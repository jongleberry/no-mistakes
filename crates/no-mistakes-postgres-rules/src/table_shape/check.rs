use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
mod keys;
mod pk;
mod properties;
use properties::{column_properties_match, column_scalar_properties_match, trigger_covers};

use super::compile::{RequiredColumn, Shape};
use super::scan::{report, shape_text};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogObjectRef, CatalogTable, SchemaCatalog};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn check_shape(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    table: &CatalogTable,
    shape: &Shape,
    catalog: &SchemaCatalog,
) -> bool {
    let object = CatalogObjectRef::Table(table.name.clone());
    let mut deferred_type = false;
    super::scan::check_comment(findings, path, table, shape, &object);
    for column in shape
        .columns
        .iter()
        .filter(|_| catalog.shape_category_known(&table.name, Category::Columns))
    {
        deferred_type |= if let Some(pattern) = &column.name_pattern {
            (column.foreign_key.is_none()
                || catalog.shape_category_known(&table.name, Category::Constraints))
                && check_pattern(
                    findings,
                    path,
                    table,
                    shape,
                    catalog,
                    &object,
                    (pattern, column),
                )
        } else {
            check_named(findings, path, table, shape, catalog, &object, column)
        };
    }
    for forbidden in &shape.forbidden {
        if table.columns.iter().any(|column| column.name == *forbidden) {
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
        && catalog.shape_category_known(&table.name, Category::Constraints)
    {
        deferred_type |= pk::check_primary_key(findings, path, table, shape, catalog, &object);
    }
    deferred_type
}

fn check_named(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    table: &CatalogTable,
    shape: &Shape,
    catalog: &SchemaCatalog,
    object: &CatalogObjectRef,
    required: &RequiredColumn,
) -> bool {
    let name = required.name.as_deref().unwrap_or_default();
    let Some(column) = table.columns.iter().find(|column| column.name == name) else {
        if !catalog.skipped().has_column(&table.name, name) {
            findings.push(report(
                path,
                object,
                &shape_text(shape, &format!("missing required column {name}")),
            ));
        }
        return false;
    };
    let mut deferred_type = false;
    if let Some(expected) = &required.data_type {
        if !column.could_have_type(expected) {
            findings.push(report(
                path,
                object,
                &shape_text(
                    shape,
                    &format!(
                        "column {name} must be {expected}, found {}",
                        column.data_type
                    ),
                ),
            ));
        } else {
            deferred_type = column.uncertain_type_owner();
        }
    }
    keys::push_nullable(findings, path, object, shape, name, required, column);
    if catalog.shape_category_known(&table.name, Category::Constraints)
        && !catalog.skipped().dropped_foreign_key(&table.name, name)
    {
        keys::push_foreign_key(findings, path, table, object, shape, name, required);
    }
    deferred_type
}

fn check_pattern(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    table: &CatalogTable,
    shape: &Shape,
    catalog: &SchemaCatalog,
    object: &CatalogObjectRef,
    (pattern, required): (&regex::Regex, &RequiredColumn),
) -> bool {
    let mut possible_match = false;
    let matched = table.columns.iter().any(|column| {
        if !pattern.is_match(&column.name) || !column_properties_match(table, column, required) {
            return false;
        }
        if required.data_type.is_some() && column.uncertain_type_owner() {
            possible_match = true;
            return false;
        }
        true
    });
    if possible_match && !matched {
        return true;
    }
    if !matched {
        let skipped = catalog
            .skipped()
            .columns(&table.name)
            .is_some_and(|cols| cols.iter().any(|col| pattern.is_match(col)));
        let dropped_fk = required.foreign_key.is_some()
            && table.columns.iter().any(|column| {
                pattern.is_match(&column.name)
                    && column_scalar_properties_match(column, required)
                    && catalog
                        .skipped()
                        .dropped_foreign_key(&table.name, &column.name)
            });
        if !skipped && !dropped_fk {
            findings.push(report(
                path,
                object,
                &shape_text(
                    shape,
                    &format!(
                        "no column matches {}{}",
                        required.pattern_source,
                        keys::pattern_suffix(required)
                    ),
                ),
            ));
        }
    }
    false
}
