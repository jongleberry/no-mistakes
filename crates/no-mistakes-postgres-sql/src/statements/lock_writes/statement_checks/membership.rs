use crate::idents::{
    ident_key, object_name_ident, object_name_identity, relation_part_key, unwrap_expr,
};
use sqlparser::ast::{
    BinaryOperator, Expr, FunctionArguments, ObjectName, Query, SetExpr, TableFactor,
    UnaryOperator, Visit, Visitor,
};
use std::{collections::BTreeMap, ops::ControlFlow};

pub(super) fn membership_query(expr: &Expr) -> Option<&Query> {
    match unwrap_expr(expr) {
        Expr::Subquery(query) => Some(query),
        Expr::Function(call)
            if object_name_ident(&call.name).is_some_and(|name| ident_key(name) == "array") =>
        {
            match &call.args {
                FunctionArguments::Subquery(query) => Some(query),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(super) fn predicates_of<'a>(predicate: &'a Expr, out: &mut Vec<&'a Expr>) {
    match unwrap_expr(predicate) {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And | BinaryOperator::Or,
            right,
        } => {
            predicates_of(left, out);
            predicates_of(right, out);
        }
        Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr,
        } => predicates_of(expr, out),
        expr => out.push(expr),
    }
}

pub(super) fn unrestricted_projection(
    query: &Query,
    positions: super::PlaceholderPositions<'_>,
) -> bool {
    matches!(query.body.as_ref(), SetExpr::Select(select) if select.selection.is_none() && select.having.is_none())
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && super::simple_select_table(query).is_some_and(|table| {
            !super::helpers::access(&table.relation, None, positions).key_identity_unproven
        })
}

pub(super) fn check_guard(
    expr: &Expr,
    ctes: &BTreeMap<String, super::VisibleCte<'_>>,
    out: &mut Vec<super::StatementLockCheck>,
) {
    if contains_guard(expr, ctes) {
        out.push(super::StatementLockCheck::Guard);
    }
}

pub(super) fn contains_lock(node: &impl Visit) -> bool {
    contains_guard(node, &BTreeMap::new())
}

pub(super) fn contains_guard(
    node: &impl Visit,
    ctes: &BTreeMap<String, super::VisibleCte<'_>>,
) -> bool {
    node.visit(&mut Guard {
        ctes,
        scopes: Vec::new(),
    })
    .is_break()
}

type Scope = (Vec<String>, Vec<*const Query>);

struct Guard<'a> {
    ctes: &'a BTreeMap<String, super::VisibleCte<'a>>,
    scopes: Vec<Scope>,
}

impl Visitor for Guard<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        let skip = self
            .scopes
            .last()
            .is_some_and(|(_, skip)| skip.contains(&(query as *const Query)));
        let local = query
            .with
            .iter()
            .flat_map(|with| &with.cte_tables)
            .map(|cte| relation_part_key(&ident_key(&cte.alias.name)))
            .collect::<Vec<_>>();
        let is_cte = |name: &ObjectName| {
            let key = object_name_identity(name);
            local.contains(&key)
                || self.ctes.contains_key(&key)
                || self.scopes.iter().any(|(scope, _)| scope.contains(&key))
        };
        if super::lock_clause::blocks_guard(query, skip, &is_cte) {
            return ControlFlow::Break(());
        }
        self.scopes
            .push((local, super::lock_clause::skipped_subqueries(query, skip)));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.scopes.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, relation: &TableFactor) -> ControlFlow<()> {
        if let TableFactor::Table {
            name, args: None, ..
        } = relation
        {
            let name = object_name_identity(name);
            if self.ctes.get(&name).is_some_and(|cte| cte.has_guard)
                && !self.scopes.iter().any(|(scope, _)| scope.contains(&name))
            {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }
}
