use super::super::{projection_labels, query_scope, SingleOutput};
use super::{Ctes, LayoutKey};
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::using_columns;
use sqlparser::ast::{
    Expr, JoinConstraint, Query, SetExpr, TableAlias, TableFactor, TableWithJoins,
};

type Columns = Vec<Option<String>>;

pub(in crate::output_label::scalar) fn query_columns(
    query: &Query,
    alias: Option<&TableAlias>,
    parent: &Ctes<'_>,
) -> Option<Columns> {
    let scope = query_scope(query, parent);
    let labels = body_column_labels(&query.body, &scope)?;
    if alias.is_some_and(|alias| alias.columns.len() > labels.len()) {
        return None;
    }
    Some(
        labels
            .into_iter()
            .enumerate()
            .map(|(index, label)| {
                alias
                    .and_then(|alias| alias.columns.get(index))
                    .map(|column| ident_key(&column.name))
                    .or(label)
            })
            .collect(),
    )
}

fn body_column_labels(body: &SetExpr, ctes: &Ctes<'_>) -> Option<Columns> {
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
    match rename_columns(joined_columns(table, ctes)?, alias)?.as_slice() {
        [Some(name)] => Some(SingleOutput::Named(name.clone())),
        [None] => Some(SingleOutput::Unnamed),
        _ => None,
    }
}

fn joined_columns(table: &TableWithJoins, ctes: &Ctes<'_>) -> Option<Columns> {
    ctes.cache
        .infer(&ctes.cache.columns, LayoutKey::join(table, ctes), || {
            expand_joined_columns(table, ctes)
        })
}

fn expand_joined_columns(table: &TableWithJoins, ctes: &Ctes<'_>) -> Option<Columns> {
    let mut left = factor_columns(&table.relation, ctes)?;
    for join in &table.joins {
        let right = factor_columns(&join.relation, ctes)?;
        let constraint = crate::statements::join_constraint(&join.join_operator);
        let merged = match constraint {
            Some(JoinConstraint::Natural) => {
                if has_unknown(&left) || has_unknown(&right) {
                    return None;
                }
                left.iter()
                    .filter_map(Clone::clone)
                    .filter(|column| named_contains(&right, column))
                    .collect()
            }
            Some(JoinConstraint::Using(_) | JoinConstraint::UsingAlias(_, _)) => {
                let merged: Vec<_> = using_columns(constraint).collect();
                if merged.is_empty()
                    || has_unknown(&left)
                    || has_unknown(&right)
                    || !merged.iter().all(|column| {
                        named_contains(&left, column) && named_contains(&right, column)
                    })
                {
                    return None;
                }
                merged
            }
            _ => Vec::new(),
        };
        left.retain(|column| !merged.iter().any(|name| column.as_deref() == Some(name)));
        left.extend(
            right
                .into_iter()
                .filter(|column| !merged.iter().any(|name| column.as_deref() == Some(name))),
        );
        if !merged.is_empty() {
            left.splice(..0, merged.into_iter().map(Some));
        }
    }
    Some(left)
}

fn has_unknown(columns: &[Option<String>]) -> bool {
    columns.iter().any(Option::is_none)
}

fn named_contains(columns: &[Option<String>], name: &str) -> bool {
    columns.iter().any(|column| column.as_deref() == Some(name))
}

fn factor_columns(factor: &TableFactor, ctes: &Ctes<'_>) -> Option<Columns> {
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
        _ => crate::statements::table_function::scalar_factor_columns(factor)
            .map(|columns| columns.into_iter().map(Some).collect()),
    }
}

fn rename_columns(mut columns: Columns, alias: Option<&TableAlias>) -> Option<Columns> {
    if let Some(alias) = alias {
        if alias.columns.len() > columns.len() {
            return None;
        }
        for (column, alias) in columns.iter_mut().zip(&alias.columns) {
            *column = Some(ident_key(&alias.name));
        }
    }
    Some(columns)
}
