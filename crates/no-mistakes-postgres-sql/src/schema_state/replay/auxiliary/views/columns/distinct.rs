use crate::idents::{ident_key, unwrap_expr};
use crate::output_label::implicit_output_label;
use crate::schema_state::SchemaColumn;
use sqlparser::ast::{
    Distinct, Expr, GroupByExpr, OrderBy, OrderByExpr, OrderByKind, Query, Select, SelectItem,
    SetExpr, Value,
};
use std::borrow::Cow;

enum OrderUpdate {
    Unchanged,
    Clear,
    Expressions(Vec<OrderByExpr>),
}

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
    let order = match &query.order_by {
        Some(order) => source_order(order, &select.projection, columns)?,
        None => OrderUpdate::Unchanged,
    };
    if distinct.is_none() && grouping.is_none() && matches!(order, OrderUpdate::Unchanged) {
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
    match order {
        OrderUpdate::Unchanged => {}
        OrderUpdate::Clear => query.order_by = None,
        OrderUpdate::Expressions(exprs) => {
            if let Some(order_by) = &mut query.order_by {
                order_by.kind = OrderByKind::Expressions(exprs);
            }
        }
    }
    Some(Cow::Owned(query))
}

fn source_order(
    order: &OrderBy,
    projection: &[SelectItem],
    input_columns: &[SchemaColumn],
) -> Option<OrderUpdate> {
    let OrderByKind::Expressions(exprs) = &order.kind else {
        return None;
    };
    if order.interpolate.is_some() || exprs.iter().any(|item| item.with_fill.is_some()) {
        return None;
    }
    let mut kept = Vec::new();
    for item in exprs {
        if order_item_ordinal(&item.expr, projection.len())?
            || targets_alias(&item.expr, projection, &[])?
        {
            continue;
        }
        if let Expr::Identifier(ident) = unwrap_expr(&item.expr) {
            let name = ident_key(ident);
            if !input_columns.iter().any(|column| column.name == name) {
                return None;
            }
        }
        kept.push(item.clone());
    }
    Some(match kept.len() {
        len if len == exprs.len() => OrderUpdate::Unchanged,
        0 => OrderUpdate::Clear,
        _ => OrderUpdate::Expressions(kept),
    })
}

fn order_item_ordinal(expr: &Expr, projection_len: usize) -> Option<bool> {
    let Expr::Value(value) = unwrap_expr(expr) else {
        return Some(false);
    };
    let Value::Number(raw, false) = &value.value else {
        return Some(false);
    };
    let index = raw.parse::<usize>().ok()?;
    (1..=projection_len).contains(&index).then_some(true)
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
            Some(true)
        }
        _ => None,
    });
    let alias = outputs.next().unwrap_or(false);
    outputs.next().is_none().then_some(alias)
}
