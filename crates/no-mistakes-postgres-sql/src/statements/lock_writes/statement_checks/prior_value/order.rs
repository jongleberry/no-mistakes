use super::{helpers, PlaceholderPositions};
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, OrderByKind, Query, SelectItem, Value};

pub(super) fn uses_prior(
    query: &Query,
    projection: &[SelectItem],
    qualifier: Option<&str>,
    key: &str,
    positions: PlaceholderPositions<'_>,
) -> bool {
    let Some(order) = &query.order_by else {
        return false;
    };
    let OrderByKind::Expressions(items) = &order.kind else {
        return true;
    };
    let projection_is_key = |item: &SelectItem| {
        let expr = match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => expr,
            _ => return false,
        };
        helpers::column(expr, qualifier, positions).as_deref() == Some(key)
    };
    items.iter().any(|item| {
        let expr = unwrap_expr(&item.expr);
        if let Expr::Value(value) = expr {
            if let Value::Number(raw, false) = &value.value {
                return raw
                    .parse::<usize>()
                    .ok()
                    .and_then(|pos| pos.checked_sub(1))
                    .and_then(|idx| projection.get(idx))
                    .is_none_or(|proj| !projection_is_key(proj));
            }
        }
        if let Expr::Identifier(ident) = expr {
            let name = ident_key(ident);
            if let Some(item) = projection.iter().find(|item| match item {
                SelectItem::ExprWithAlias { alias, .. } => ident_key(alias) == name,
                SelectItem::UnnamedExpr(expr) => {
                    crate::output_label::implicit_output_label(expr).as_deref() == Some(&name)
                }
                _ => false,
            }) {
                return !projection_is_key(item);
            }
        }
        helpers::column(expr, qualifier, positions).as_deref() != Some(key)
    })
}
