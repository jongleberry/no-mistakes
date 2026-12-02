use crate::fx::FxHashSet;
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::keyed_lookups::grouping::grouping_keys;
use crate::statements::keyed_lookups::table::output_label;
use sqlparser::ast::{Distinct, Expr, GroupByExpr, OrderByKind, Query, Select};

pub(super) fn query_target_names(query: &Query) -> impl Iterator<Item = *const Expr> + '_ {
    let order = query.order_by.as_ref().and_then(|order| {
        if let OrderByKind::Expressions(items) = &order.kind {
            Some(items)
        } else {
            None
        }
    });
    let select = crate::output_label::leftmost_output(&query.body).as_select();
    standalone_names(order.into_iter().flatten().map(|item| &item.expr), select)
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
    standalone_names(distinct.iter().chain(grouping), Some(select))
}

fn standalone_names<'a>(
    expressions: impl Iterator<Item = &'a Expr> + 'a,
    select: Option<&Select>,
) -> impl Iterator<Item = *const Expr> + 'a {
    let labels = select.map(|select| {
        select
            .projection
            .iter()
            .filter_map(|item| output_label(item, &select.from))
            .collect::<FxHashSet<_>>()
    });
    expressions
        .map(unwrap_expr)
        .filter(move |expr| {
            matches!(expr, Expr::Identifier(name) if labels.as_ref().is_none_or(|labels| labels.contains(&ident_key(name))))
        })
        .map(std::ptr::from_ref)
}
