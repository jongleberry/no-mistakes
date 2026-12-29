use super::{aggregate, functions};
use crate::erased_visit::VisitErased;
use sqlparser::ast::Query;

/// A correlated filter only proves a match if the SELECT needs an input row.
pub(crate) fn may_emit_empty_group(query: &Query) -> bool {
    use sqlparser::ast::{Expr, GroupByExpr, SetExpr, Visitor};
    use std::ops::ControlFlow;
    let SetExpr::Select(select) = &*query.body else {
        return false;
    };
    if aggregate::has_implicit_group(query, select) {
        return true;
    }
    // An unknown function may be a user-defined aggregate. Include calls in
    // ORDER BY, DISTINCT ON and window specifications, but not nested queries.
    #[derive(Default)]
    struct Calls(usize);
    impl Visitor for Calls {
        type Break = ();
        fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            self.0 += 1;
            ControlFlow::Continue(())
        }
        fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            self.0 -= 1;
            ControlFlow::Continue(())
        }
        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if let Expr::Function(f) = expr {
                if self.0 == 0
                    && f.over.is_none()
                    && (functions::is_aggregate(&f.name) || functions::projection_can_expand(f))
                {
                    return ControlFlow::Break(());
                }
            }
            ControlFlow::Continue(())
        }
    }
    let mut calls = Calls::default();
    matches!(&select.group_by, GroupByExpr::Expressions(keys, _) if keys.is_empty())
        && (select.projection.visit_erased(&mut calls).is_break()
            || select.distinct.visit_erased(&mut calls).is_break()
            || select.named_window.visit_erased(&mut calls).is_break()
            || query.order_by.visit_erased(&mut calls).is_break())
}
