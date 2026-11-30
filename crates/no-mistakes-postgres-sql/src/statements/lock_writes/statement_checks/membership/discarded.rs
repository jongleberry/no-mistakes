use sqlparser::ast::{Distinct, Expr, Query, SetExpr, Visit, Visitor};
use std::{collections::BTreeSet, ops::ControlFlow};

pub(super) fn collect(expr: &Expr, queries: &mut BTreeSet<*const Query>) {
    if let Expr::Exists { subquery, .. } = expr {
        if let SetExpr::Select(select) = subquery.body.as_ref() {
            if !matches!(select.distinct, Some(Distinct::On(_)))
                && subquery.order_by.is_none()
                && subquery.limit_clause.is_none()
                && subquery.fetch.is_none()
            {
                let _ = select.projection.visit(&mut Discarded(queries));
            }
        }
    }
}

struct Discarded<'a>(&'a mut BTreeSet<*const Query>);

impl Visitor for Discarded<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.0.insert(query);
        ControlFlow::Continue(())
    }
}
