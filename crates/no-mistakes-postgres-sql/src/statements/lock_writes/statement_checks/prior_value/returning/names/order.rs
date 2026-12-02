use super::outputs::{item_label, leftmost, values_labels};
use super::FromScope;
use crate::fx::FxHashSet;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, OrderBy, OrderByKind, Query, SetExpr};

pub(in super::super) struct QueryOrder {
    order: Option<*const OrderBy>,
    output_refs: FxHashSet<*const Expr>,
    pub(in super::super) scope: FromScope,
}

impl QueryOrder {
    pub(in super::super) fn new(query: &Query) -> Self {
        let mut result = Self {
            order: None,
            output_refs: FxHashSet::default(),
            scope: FromScope::default(),
        };
        let Some(order) = &query.order_by else {
            return result;
        };
        result.order = Some(order);
        if let SetExpr::Select(select) = query.body.as_ref() {
            result.scope = FromScope::new(select);
        }
        if let OrderByKind::Expressions(order) = &order.kind {
            let labels: Vec<_> = match leftmost(&query.body) {
                SetExpr::Select(select) => {
                    select.projection.iter().filter_map(item_label).collect()
                }
                SetExpr::Values(values) => values_labels(values),
                _ => Vec::new(),
            };
            result.output_refs.extend(order.iter().filter_map(|item| {
                if matches!(unwrap_expr(&item.expr), Expr::Identifier(name) if labels.contains(&ident_key(name))) {
                    Some(std::ptr::from_ref(unwrap_expr(&item.expr)))
                } else {
                    None
                }
            }));
        }
        result
    }

    pub(in super::super) fn is_order(&self, order: &OrderBy) -> bool {
        self.order
            .is_some_and(|query_order| std::ptr::eq(query_order, order))
    }

    pub(in super::super) fn is_output_ref(&self, expr: &Expr) -> bool {
        self.output_refs
            .contains(&std::ptr::from_ref(unwrap_expr(expr)))
    }
}
