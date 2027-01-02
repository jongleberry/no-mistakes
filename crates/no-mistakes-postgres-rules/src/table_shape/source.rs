//! Inspect individual declarations in the request's schema facts, before replay.
mod validate;
use super::compile::{ColumnTarget, Compiled, RequiredColumn, Shape};
use super::expr::{expr_calls_function, expr_is_generated_from};
use super::scan::{report, shape_text};
use crate::column_naming::canonical_base_type;
use no_mistakes_postgres_engine::CatalogObjectRef;
use no_mistakes_postgres_sql::schema_state::{
    SqlSchemaColumnDef as Column, SqlSchemaConstraintDef as Constraint,
    SqlSchemaCreateTable as Table, SqlSchemaEventKind,
};
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::{config::rules::entry_message::with_message, finding::RuleFinding};
use regex::Captures;
pub(super) use validate::{types, validate};

pub fn evaluate_source(
    compiled: &Compiled,
    path: &str,
    file: &SqlSchemaFileFacts,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for event in super::source_declarations(file) {
        let SqlSchemaEventKind::CreateTable(table) = &event.kind else {
            continue;
        };
        if table.of_type {
            continue;
        }
        for shape in &compiled.shapes {
            if !shape.table_pattern.is_match(&table.table.name) || !matches_key(table, shape) {
                continue;
            }
            let eligible = |c: &&Column| !shape.stored_columns_only || c.generated.is_none();
            let columns = || table.columns.iter().filter(eligible);
            let find = |name: &str| columns().find(|c| c.name == name);
            if !shape.match_columns.iter().all(|name| find(name).is_some()) {
                continue;
            }
            let mut emit = |column: Option<&Column>, detail: String| {
                let name = table.table.name.clone();
                let object = match column {
                    Some(c) => CatalogObjectRef::Column {
                        table: name,
                        column: c.name.clone(),
                    },
                    None => CatalogObjectRef::Table(name),
                };
                let mut finding = report(path, &object, &shape_text(shape, &detail));
                finding.line = column.map_or(event.line, |c| c.line);
                finding.message = with_message(compiled.message.as_deref(), finding.message);
                findings.push(finding);
            };
            let mut check = |anchor: Option<&Column>, captures: Option<&Captures<'_>>| {
                if let Some(column) = anchor {
                    check_type(column, shape, &mut emit);
                }
                for name in &shape.forbidden {
                    if let Some(c) = find(name) {
                        emit(anchor.or(Some(c)), format!("forbidden column {name}"));
                    }
                }
                for required in &shape.columns {
                    check_required(table, required, anchor, captures, &mut emit);
                }
            };
            if let Some(pattern) = &shape.match_column_pattern {
                for c in columns() {
                    if let Some(caps) = pattern.captures(&c.name) {
                        check(Some(c), Some(&caps));
                    }
                }
            } else {
                check(
                    shape.match_columns.first().and_then(|name| find(name)),
                    None,
                );
            }
        }
    }
    findings
}

fn matches_key(table: &Table, shape: &Shape) -> bool {
    let Some(function) = &shape.match_primary_key_default_function else {
        return true;
    };
    table.constraints.iter().any(|constraint| {
        let Constraint::PrimaryKey { columns, .. } = constraint else {
            return false;
        };
        table.columns.iter().any(|c| {
            columns.contains(&c.name)
                && shape
                    .match_primary_key_column
                    .as_ref()
                    .is_none_or(|key| *key == c.name)
                && c.default_expression
                    .as_ref()
                    .is_some_and(|expr| expr_calls_function(expr, function))
        })
    })
}

fn check_type<'a>(
    column: &'a Column,
    shape: &Shape,
    emit: &mut impl FnMut(Option<&'a Column>, String),
) {
    if shape.allowed_types.is_empty() && shape.forbidden_types.is_empty() {
        return;
    }
    let ty = canonical_base_type(&column.data_type);
    if shape.forbidden_types.contains(&ty) {
        emit(Some(column), format!("forbidden type {}", column.data_type));
    } else if !shape.allowed_types.is_empty() && !shape.allowed_types.contains(&ty) {
        emit(
            Some(column),
            format!(
                "expected one of {}, found {}",
                shape.allowed_types.join(", "),
                column.data_type
            ),
        );
    }
}

fn check_required<'a>(
    table: &'a Table,
    required: &RequiredColumn,
    anchor: Option<&'a Column>,
    captures: Option<&Captures<'_>>,
    emit: &mut impl FnMut(Option<&'a Column>, String),
) {
    let names = match &required.target {
        ColumnTarget::Name(name) => vec![name.expand(captures)],
        ColumnTarget::Names(names) => names.iter().map(|name| name.expand(captures)).collect(),
        ColumnTarget::Pattern { .. } => Vec::new(),
    };
    let mut first = None;
    for c in &table.columns {
        let matches = match &required.target {
            ColumnTarget::Pattern { regex, .. } => regex.is_match(&c.name),
            _ => names.contains(&c.name),
        };
        if !matches {
            continue;
        }
        first.get_or_insert(c);
        if required
            .data_type
            .as_ref()
            .is_some_and(|ty| canonical_base_type(ty) != canonical_base_type(&c.data_type))
        {
            continue;
        }
        if let Some(expected) = &required.generated_from {
            // A repeated column can inherit its parent's generation expression.
            if !table.inherits.is_empty()
                && c.generated_expression.is_none()
                && c.default_expression.is_none()
                && c.identity.is_none()
                && !c.is_serial
            {
                return;
            }
            if !c.generated_expression.as_ref().is_some_and(|expr| {
                expr_is_generated_from(expr, &expected.function, &expected.column)
            }) {
                continue;
            }
        }
        return;
    }
    // A copied or inherited column could satisfy a pattern or any undeclared alternative.
    if !table.columns_complete
        && (matches!(required.target, ColumnTarget::Pattern { .. })
            || names
                .iter()
                .any(|name| !table.columns.iter().any(|c| &c.name == name)))
    {
        return;
    }
    let mut detail = match &required.target {
        ColumnTarget::Pattern { source, .. } => format!("requires column matching {source}"),
        _ => format!("requires column {}", names.join(" or ")),
    };
    if let Some(ty) = &required.data_type {
        detail.push_str(&format!(" of type {ty}"));
    }
    if let Some(expected) = &required.generated_from {
        detail.push_str(&format!(
            " generated as {}({})",
            expected.function.display(),
            expected.column
        ));
    }
    emit(first.or(anchor), detail);
}
