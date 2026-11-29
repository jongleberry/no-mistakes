use crate::idents::{ident_key, object_name_ident, unwrap_expr};
use sqlparser::ast::{
    BinaryOperator, Expr, FunctionArguments, Query, UnaryOperator, Visit, Visitor,
};
use std::ops::ControlFlow;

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

pub(super) fn contains_lock(query: &Query) -> bool {
    struct Lock;
    impl Visitor for Lock {
        type Break = ();

        fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            if super::blocking_lock(query) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        }
    }
    query.visit(&mut Lock).is_break()
}
