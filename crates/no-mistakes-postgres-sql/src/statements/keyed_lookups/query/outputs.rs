mod wildcard_owners;
use self::wildcard_owners::WildcardOwners;
use super::super::expr_norm::function::pure_name;
use super::super::select_item_expr;
use crate::idents::{object_name_identity, unwrap_expr};
use sqlparser::ast::{
    visit_expressions, Distinct, Expr, Function, GroupByExpr, Query, Select, TableFactor, Visit,
    Visitor,
};
use std::ops::ControlFlow;

pub(super) fn select_has_plain_outputs(select: &Select) -> bool {
    select.having.is_none()
        && matches!(
            select.distinct,
            None | Some(Distinct::All | Distinct::Distinct)
        )
        && matches!(&select.group_by, GroupByExpr::Expressions(exprs, modifiers)
            if exprs.is_empty() && modifiers.is_empty())
        && select
            .projection
            .iter()
            .filter_map(select_item_expr)
            .all(plain_output)
}

pub(in crate::statements::keyed_lookups) fn plain_output(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Identifier(_) | Expr::CompoundIdentifier(_) | Expr::Value(_) => true,
        Expr::Subquery(query) => query.visit(&mut AggregateOwners::default()).is_continue(),
        _ => false,
    }
}

fn possible_outer_aggregate(expr: &Expr, wildcard_owners: &WildcardOwners) -> ControlFlow<()> {
    let Expr::Function(function) = expr else {
        return ControlFlow::Continue(());
    };
    if function.over.is_some() || known_scalar(function) {
        return ControlFlow::Continue(());
    }
    if wildcard_owners.function_may_use_outside_row(function) {
        return ControlFlow::Break(());
    }
    visit_expressions(function, |input| match input {
        Expr::Identifier(_) | Expr::CompoundIdentifier(_) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    })
}

fn known_scalar(function: &Function) -> bool {
    pure_name(function).is_some()
        || matches!(
            object_name_identity(&function.name).as_str(),
            "pg_catalog.row_to_json" | "pg_catalog.to_json" | "pg_catalog.to_jsonb"
        )
}

pub(in crate::statements::keyed_lookups) fn per_row_output(expr: &Expr) -> bool {
    if matches!(
        unwrap_expr(expr),
        Expr::Identifier(_) | Expr::CompoundIdentifier(_) | Expr::Value(_) | Expr::Subquery(_)
    ) {
        return plain_output(expr);
    }

    expr.visit(&mut AggregateOwners::default()).is_continue()
}

#[derive(Default)]
struct AggregateOwners {
    queries: Vec<OutputQuery>,
    wildcard_owners: WildcardOwners,
}

struct OutputQuery {
    direct_select: Option<*const Select>,
    retaining_select: bool,
}

impl Visitor for AggregateOwners {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.queries.push(OutputQuery {
            direct_select: query.body.as_select().map(std::ptr::from_ref),
            retaining_select: false,
        });
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        if self
            .queries
            .pop()
            .is_some_and(|query| query.retaining_select)
        {
            self.wildcard_owners.leave_scope();
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.wildcard_owners.enter_select(select);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        if let Some(query) = self
            .queries
            .last_mut()
            .filter(|query| query.direct_select == Some(std::ptr::from_ref(select)))
        {
            query.retaining_select = true;
        } else {
            self.wildcard_owners.leave_scope();
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let TableFactor::NestedJoin {
            table_with_joins,
            alias: Some(_),
        } = factor
        {
            self.wildcard_owners
                .enter_chains(std::slice::from_ref(table_with_joins));
        }
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if matches!(factor, TableFactor::NestedJoin { alias: Some(_), .. }) {
            self.wildcard_owners.leave_scope();
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if !self.queries.is_empty() {
            return possible_outer_aggregate(expr, &self.wildcard_owners);
        }
        if matches!(expr, Expr::Function(function)
            if function.over.is_none() && !known_scalar(function))
        {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}

pub(super) fn grouping_needs_rows(group_by: &GroupByExpr) -> bool {
    matches!(group_by, GroupByExpr::Expressions(exprs, _) if exprs.iter().any(nonempty_group_key))
}

fn nonempty_group_key(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Rollup(_) | Expr::Cube(_) => false,
        Expr::GroupingSets(options) => options.iter().all(|set| set.iter().any(nonempty_group_key)),
        Expr::Tuple(keys) => keys.iter().any(nonempty_group_key),
        _ => true,
    }
}
