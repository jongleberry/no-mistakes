use super::QueryFrame;
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, OrderByKind, Query, SetExpr};

impl QueryFrame {
    pub(super) fn new(query: &Query, scalar: bool, scope_depth: usize) -> Self {
        let mut cte_names = FxHashSet::default();
        let mut pending_ctes = FxHashMap::default();
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = ident_key(&cte.alias.name);
                if with.recursive {
                    cte_names.insert(name);
                } else {
                    pending_ctes.insert(std::ptr::from_ref(cte.query.as_ref()), name);
                }
            }
        }
        let sort_names = query
            .order_by
            .iter()
            .filter_map(|order| match &order.kind {
                OrderByKind::Expressions(expressions) => Some(expressions),
                _ => None,
            })
            .flatten()
            .map(|item| unwrap_expr(&item.expr))
            .filter(|expr| matches!(expr, Expr::Identifier(_)))
            .map(std::ptr::from_ref)
            .collect();
        Self {
            cte_names,
            pending_ctes,
            sort_names,
            set_output_only: matches!(query.body.as_ref(), SetExpr::SetOperation { .. }),
            direct_select: query.body.as_select().map(std::ptr::from_ref),
            scalar,
            scope_depth,
            retained_scope: false,
        }
    }
}

pub(super) fn mark_scalar_body(body: &SetExpr, scalar_queries: &mut FxHashSet<*const Query>) {
    let mut bodies = vec![body];
    while let Some(body) = bodies.pop() {
        match body {
            SetExpr::Query(query) => {
                scalar_queries.insert(std::ptr::from_ref(query.as_ref()));
            }
            SetExpr::SetOperation { left, right, .. } => {
                bodies.push(left);
                bodies.push(right);
            }
            _ => {}
        }
    }
}
