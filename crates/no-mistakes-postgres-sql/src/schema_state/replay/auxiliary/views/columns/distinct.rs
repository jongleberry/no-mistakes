use crate::idents::{ident_key, unwrap_expr};
use crate::output_label::implicit_output_label;
use crate::schema_state::SchemaColumn;
use sqlparser::ast::{Distinct, Expr, GroupByExpr, Query, Select, SelectItem, SetExpr};
use std::borrow::Cow;

pub(super) fn column_query<'a>(
    query: &'a Query,
    select: &Select,
    columns: &[SchemaColumn],
) -> Option<Cow<'a, Query>> {
    let distinct = match &select.distinct {
        Some(Distinct::On(keys)) => source_keys(keys, &select.projection, &[])?.map(Distinct::On),
        _ => None,
    };
    let GroupByExpr::Expressions(keys, modifiers) = &select.group_by else {
        return None;
    };
    if keys
        .iter()
        .any(|key| matches!(key, Expr::GroupingSets(_) | Expr::Cube(_) | Expr::Rollup(_)))
    {
        return None;
    }
    let grouping = source_keys(keys, &select.projection, columns)?;
    if distinct.is_none() && grouping.is_none() {
        return Some(Cow::Borrowed(query));
    }
    let mut query = query.clone();
    let SetExpr::Select(select) = query.body.as_mut() else {
        unreachable!("column query has a SELECT body");
    };
    if let Some(distinct) = distinct {
        select.distinct = Some(distinct);
    }
    if let Some(keys) = grouping {
        select.group_by = GroupByExpr::Expressions(keys, modifiers.clone());
    }
    Some(Cow::Owned(query))
}

fn source_keys(
    keys: &[Expr],
    projection: &[SelectItem],
    input_columns: &[SchemaColumn],
) -> Option<Option<Vec<Expr>>> {
    let mut source_keys = Vec::new();
    for key in keys {
        if !targets_alias(key, projection, input_columns)? {
            source_keys.push(key.clone());
        }
    }
    Some((source_keys.len() != keys.len()).then_some(source_keys))
}

fn targets_alias(
    key: &Expr,
    projection: &[SelectItem],
    input_columns: &[SchemaColumn],
) -> Option<bool> {
    let Expr::Identifier(ident) = unwrap_expr(key) else {
        return Some(false);
    };
    let name = ident_key(ident);
    if input_columns.iter().any(|column| column.name == name) {
        return Some(false);
    }
    let mut outputs = projection.iter().filter_map(|item| match item {
        SelectItem::ExprWithAlias { alias, .. } if ident_key(alias) == name => Some(true),
        SelectItem::UnnamedExpr(expr) if implicit_output_label(expr).as_ref() == Some(&name) => {
            Some(false)
        }
        _ => None,
    });
    let alias = outputs.next().unwrap_or(false);
    outputs.next().is_none().then_some(alias)
}
