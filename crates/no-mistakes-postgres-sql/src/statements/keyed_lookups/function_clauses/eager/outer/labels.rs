use crate::idents::unwrap_expr;
use crate::statements::keyed_lookups::grouping::grouping_keys;
use sqlparser::ast::{Distinct, Expr, GroupByExpr, OrderByKind, Query, Select};

pub(super) fn query_target_names(query: &Query) -> impl Iterator<Item = *const Expr> + '_ {
    let order = query.order_by.as_ref().and_then(|order| {
        if let OrderByKind::Expressions(items) = &order.kind {
            Some(items)
        } else {
            None
        }
    });
    standalone_names(order.into_iter().flatten().map(|item| &item.expr))
}

pub(super) fn select_target_names(select: &Select) -> impl Iterator<Item = *const Expr> + '_ {
    let distinct = match &select.distinct {
        Some(Distinct::On(items)) => items.as_slice(),
        _ => &[],
    };
    let grouping = match &select.group_by {
        GroupByExpr::Expressions(items, _) => grouping_keys(items),
        _ => Vec::new(),
    };
    standalone_names(distinct.iter().chain(grouping))
}

fn standalone_names<'a>(
    expressions: impl Iterator<Item = &'a Expr> + 'a,
) -> impl Iterator<Item = *const Expr> + 'a {
    expressions
        .map(unwrap_expr)
        .filter(|expr| matches!(expr, Expr::Identifier(_)))
        .map(std::ptr::from_ref)
}
