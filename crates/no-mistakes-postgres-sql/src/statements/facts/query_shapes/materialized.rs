use crate::idents::unwrap_expr;
use sqlparser::ast::{
    Cte, CteAsMaterialized, Distinct, Expr, GroupByExpr, SelectItem, SetExpr, UnaryOperator,
};

pub(super) fn is_constant(cte: &Cte) -> bool {
    let query = &cte.query;
    let SetExpr::Select(select) = &*query.body else {
        return false;
    };
    cte.materialized == Some(CteAsMaterialized::Materialized)
        && query.with.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && query.locks.is_empty()
        && query.order_by.is_none()
        && select.into.is_none()
        && select.from.is_empty()
        && select.selection.is_none()
        && select.having.is_none()
        && select.named_window.is_empty()
        && match &select.distinct {
            Some(Distinct::On(expressions)) => expressions.iter().all(constant),
            _ => true,
        }
        && matches!(&select.group_by, GroupByExpr::Expressions(items, modifiers)
            if items.is_empty() && modifiers.is_empty())
        && !select.projection.is_empty()
        && select.projection.iter().all(|item| match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
                constant(expr)
            }
            _ => false,
        })
}

fn constant(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Value(_) | Expr::TypedString(_) => true,
        Expr::Interval(interval) => constant(&interval.value),
        Expr::Cast { expr, .. }
        | Expr::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus,
            expr,
        } => constant(expr),
        _ => false,
    }
}
