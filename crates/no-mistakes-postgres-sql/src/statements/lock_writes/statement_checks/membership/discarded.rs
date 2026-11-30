use sqlparser::ast::{Distinct, Expr, GroupByExpr, Query, SetExpr, Visit, Visitor};
use std::{collections::BTreeSet, ops::ControlFlow};

pub(super) fn collect(expr: &Expr, queries: &mut BTreeSet<*const Query>) {
    let Expr::Exists { subquery, .. } = expr else {
        return;
    };
    let SetExpr::Select(select) = subquery.body.as_ref() else {
        return;
    };
    if matches!(select.distinct, Some(Distinct::On(_)))
        || !matches!(&select.group_by, GroupByExpr::Expressions(keys, modifiers) if keys.is_empty() && modifiers.is_empty())
        || select.having.is_some()
        || subquery.order_by.is_some()
        || subquery.limit_clause.is_some()
        || subquery.fetch.is_some()
        || !subquery.locks.is_empty()
    {
        return;
    }
    let mut projection = Projection::default();
    if select.projection.visit(&mut projection).is_continue() {
        queries.extend(projection.queries);
    }
}

#[derive(Default)]
struct Projection {
    queries: Vec<*const Query>,
    depth: usize,
}

impl Visitor for Projection {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        // Without function resolution a projection call may be an aggregate or return a set.
        if self.depth == 0 && matches!(expr, Expr::Function(_)) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if self.depth == 0 {
            self.queries.push(query);
        }
        self.depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.depth -= 1;
        ControlFlow::Continue(())
    }
}
