use super::{helpers, PlaceholderPositions};
use crate::idents::unwrap_expr;
use sqlparser::ast::{Expr, OrderByKind, Query, SelectItem, Value};

pub(super) fn uses_prior(
    query: &Query,
    projection: &[SelectItem],
    qualifier: Option<&str>,
    key: &str,
    projected_key: &str,
    positions: PlaceholderPositions<'_>,
) -> bool {
    let Some(order) = &query.order_by else {
        return false;
    };
    let OrderByKind::Expressions(items) = &order.kind else {
        return true;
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
                    .is_none_or(|proj| {
                        let expr = match proj {
                            SelectItem::UnnamedExpr(expr)
                            | SelectItem::ExprWithAlias { expr, .. } => expr,
                            _ => return true,
                        };
                        helpers::column(expr, qualifier, positions).as_deref() != Some(key)
                    });
            }
        }
        let col = helpers::column(expr, qualifier, positions);
        col.as_deref() != Some(key) && col.as_deref() != Some(projected_key)
    })
}
