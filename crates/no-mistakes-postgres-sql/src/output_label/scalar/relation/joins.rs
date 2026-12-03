use super::super::{projection_labels, query_scope, SingleOutput};
use super::{Ctes, LayoutKey};
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::using_columns;
use sqlparser::ast::{
    Expr, JoinConstraint, Query, SetExpr, TableAlias, TableFactor, TableWithJoins,
};

pub(in crate::output_label::scalar) fn query_columns(
    query: &Query,
    alias: Option<&TableAlias>,
    parent: &Ctes<'_>,
) -> Option<Vec<String>> {
    let scope = query_scope(query, parent);
    let labels = body_column_labels(&query.body, &scope)?;
    if alias.is_some_and(|alias| alias.columns.len() > labels.len()) {
        return None;
    }
    labels
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            alias
                .and_then(|alias| alias.columns.get(index))
                .map(|column| ident_key(&column.name))
                .or(label)
        })
        .collect()
}

fn body_column_labels(body: &SetExpr, ctes: &Ctes<'_>) -> Option<Vec<Option<String>>> {
    match body {
        SetExpr::Query(query) => return body_column_labels(&query.body, &query_scope(query, ctes)),
        SetExpr::SetOperation { left, .. } => return body_column_labels(left, ctes),
        SetExpr::Values(values) => {
            let row = values.rows.first()?;
            let width = row.len();
            if width == 0
                || values.rows.iter().any(|row| {
                    row.len() != width
                        || row.iter().any(|expr| {
                            matches!(
                                unwrap_expr(expr),
                                Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
                            )
                        })
                })
            {
                return None;
            }
            return Some((1..=width).map(|i| Some(format!("column{i}"))).collect());
        }
        _ => {}
    }
    projection_labels(body, ctes)
}

pub(super) fn nested_join_output(
    table: &TableWithJoins,
    ctes: &Ctes<'_>,
    alias: Option<&TableAlias>,
) -> Option<SingleOutput> {
    let columns = rename_columns(joined_columns(table, ctes)?, alias)?;
    let [name] = columns.try_into().ok()?;
    Some(SingleOutput::Named(name))
}

fn joined_columns(table: &TableWithJoins, ctes: &Ctes<'_>) -> Option<Vec<String>> {
    ctes.cache
        .infer(&ctes.cache.columns, LayoutKey::join(table, ctes), || {
            expand_joined_columns(table, ctes)
        })
}

fn expand_joined_columns(table: &TableWithJoins, ctes: &Ctes<'_>) -> Option<Vec<String>> {
    let mut left = factor_columns(&table.relation, ctes)?;
    for join in &table.joins {
        let right = factor_columns(&join.relation, ctes)?;
        let constraint = crate::statements::join_constraint(&join.join_operator);
        let merged = match constraint {
            Some(JoinConstraint::Natural) => left
                .iter()
                .filter(|column| right.contains(column))
                .cloned()
                .collect(),
            Some(JoinConstraint::Using(_) | JoinConstraint::UsingAlias(_, _)) => {
                let merged: Vec<_> = using_columns(constraint).collect();
                if merged.is_empty()
                    || !merged
                        .iter()
                        .all(|column| left.contains(column) && right.contains(column))
                {
                    return None;
                }
                merged
            }
            _ => Vec::new(),
        };
        left.retain(|column| !merged.contains(column));
        left.extend(right.into_iter().filter(|column| !merged.contains(column)));
        if !merged.is_empty() {
            left.splice(..0, merged);
        }
    }
    Some(left)
}

fn factor_columns(factor: &TableFactor, ctes: &Ctes<'_>) -> Option<Vec<String>> {
    match factor {
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => rename_columns(joined_columns(table_with_joins, ctes)?, alias.as_ref()),
        TableFactor::Derived {
            subquery,
            alias,
            lateral,
            ..
        } => {
            let visible = ctes.relation_prefix(factor, *lateral, ctes.active);
            visible.cache.infer(
                &visible.cache.columns,
                LayoutKey::derived(factor, &visible),
                || query_columns(subquery, alias.as_ref(), &visible),
            )
        }
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } => {
            let [part] = name.0.as_slice() else {
                return None;
            };
            rename_columns(ctes.columns(&ident_key(part.as_ident()?))?, alias.as_ref())
        }
        _ => crate::statements::table_function::scalar_factor_columns(factor),
    }
}

fn rename_columns(mut columns: Vec<String>, alias: Option<&TableAlias>) -> Option<Vec<String>> {
    if let Some(alias) = alias {
        if alias.columns.len() > columns.len() {
            return None;
        }
        for (column, alias) in columns.iter_mut().zip(&alias.columns) {
            *column = ident_key(&alias.name);
        }
    }
    Some(columns)
}
