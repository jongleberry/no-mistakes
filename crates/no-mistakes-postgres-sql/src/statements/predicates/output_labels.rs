use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, Query, SelectItem, SetExpr, TableAlias};

pub(in crate::statements::predicates) fn strict_derived_columns(
    subquery: &Query,
    alias: Option<&TableAlias>,
) -> Option<Vec<String>> {
    let columns = strict_query_labels(subquery)?;
    columns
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

fn strict_query_labels(query: &Query) -> Option<Vec<Option<String>>> {
    strict_set_labels(&query.body)
}

fn strict_set_labels(body: &SetExpr) -> Option<Vec<Option<String>>> {
    match body {
        SetExpr::Select(select) => {
            if select.projection.iter().any(|item| {
                matches!(
                    item,
                    SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
                )
            }) {
                return None;
            }
            Some(
                select
                    .projection
                    .iter()
                    .map(strict_projection_label)
                    .collect(),
            )
        }
        SetExpr::Query(query) => strict_query_labels(query),
        SetExpr::SetOperation { left, .. } => strict_set_labels(left),
        SetExpr::Values(values) => {
            let row = values.rows.first()?;
            if row.content.iter().any(|expr| {
                matches!(
                    unwrap_expr(expr),
                    Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
                )
            }) {
                return None;
            }
            Some(
                (0..row.content.len())
                    .map(|index| Some(format!("column{}", index + 1)))
                    .collect(),
            )
        }
        _ => None,
    }
}

fn strict_projection_label(item: &SelectItem) -> Option<String> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
        SelectItem::UnnamedExpr(expr) => match unwrap_expr(expr) {
            Expr::Identifier(ident) => Some(ident_key(ident)),
            Expr::CompoundIdentifier(parts) => parts.last().map(ident_key),
            _ => None,
        },
        _ => None,
    }
}
