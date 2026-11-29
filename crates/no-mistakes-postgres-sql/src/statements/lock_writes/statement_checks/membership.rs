use crate::idents::{
    ident_key, object_name_ident, object_name_identity, relation_part_key, unwrap_expr,
};
use sqlparser::ast::{
    BinaryOperator, Expr, FunctionArguments, ObjectName, Query, SetExpr, UnaryOperator, Visit,
    Visitor,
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
    ctes: &BTreeMap<String, super::LockingCte<'_>>,
    out: &mut Vec<super::StatementLockCheck>,
) {
    if expr
        .visit(&mut Guard {
            ctes,
            scopes: Vec::new(),
        })
        .is_break()
    {
        out.push(super::StatementLockCheck::Guard);
    }
}

pub(super) fn contains_lock(node: &impl Visit) -> bool {
    node.visit(&mut Guard {
        ctes: &BTreeMap::new(),
        scopes: Vec::new(),
    })
    .is_break()
}

struct Guard<'a> {
    ctes: &'a BTreeMap<String, super::LockingCte<'a>>,
    scopes: Vec<Vec<String>>,
}

impl Visitor for Guard<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if super::lock_clause::blocks_guard(query) {
            return ControlFlow::Break(());
        }
        self.scopes.push(
            query
                .with
                .iter()
                .flat_map(|with| &with.cte_tables)
                .map(|cte| relation_part_key(&ident_key(&cte.alias.name)))
                .collect(),
        );
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.scopes.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, relation: &ObjectName) -> ControlFlow<()> {
        if !self.ctes.is_empty() {
            let name = object_name_identity(relation);
            if self.ctes.contains_key(&name)
                && !self.scopes.iter().any(|scope| scope.contains(&name))
            {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }
}
