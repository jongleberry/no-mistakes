use crate::erased_visit::VisitErased;
use sqlparser::ast::{Expr, GroupByExpr, LimitClause, Query, SetExpr, Value, Visitor};
use std::{collections::BTreeSet, ops::ControlFlow};

pub(super) fn collect(expr: &Expr, queries: &mut BTreeSet<*const Query>) {
    let Expr::Exists { subquery, .. } = expr else {
        return;
    };
    let SetExpr::Select(select) = subquery.body.as_ref() else {
        return;
    };
    if !matches!(&select.group_by, GroupByExpr::Expressions(keys, modifiers) if keys.is_empty() && modifiers.is_empty())
        || select.having.is_some()
        || !projection_independent_limit(subquery.limit_clause.as_ref())
        || subquery.fetch.is_some()
        || !subquery.locks.is_empty()
    {
        return;
    }
    let mut projection = Projection::default();
    if select
        .projection
        .visit_erased(&mut projection)
        .is_continue()
        && select.distinct.visit_erased(&mut projection).is_continue()
        && subquery
            .order_by
            .visit_erased(&mut projection)
            .is_continue()
    {
        queries.extend(projection.queries);
    }
}

fn projection_independent_limit(limit: Option<&LimitClause>) -> bool {
    match limit {
        None => true,
        Some(LimitClause::LimitOffset {
            limit: Some(limit),
            offset: None,
            limit_by,
        }) if limit_by.is_empty() => matches!(
            crate::idents::unwrap_expr(limit),
            Expr::Value(value) if matches!(&value.value, Value::Null)
                || matches!(&value.value, Value::Number(number, _) if number.parse::<i64>().is_ok_and(|n| n > 0))
        ),
        _ => false,
    }
}

pub(in super::super) fn zero_limit(query: &Query) -> bool {
    matches!(&query.limit_clause,
        Some(LimitClause::LimitOffset { limit: Some(limit), limit_by, .. })
            if limit_by.is_empty() && matches!(crate::idents::unwrap_expr(limit),
                Expr::Value(value) if matches!(&value.value, Value::Number(number, false)
                    if number.parse::<i64>() == Ok(0))))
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
        if self.depth == 0
            && matches!(expr, Expr::Function(_))
            && super::membership_query(expr).is_none()
        {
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
