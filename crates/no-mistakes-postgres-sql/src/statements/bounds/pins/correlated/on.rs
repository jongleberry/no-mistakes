//! Resolve each ON before later JOIN children can change its lexical namespace.
use super::{
    scope::{Scope, ScopedReads},
    Frame,
};
use sqlparser::ast::{Expr, JoinConstraint, JoinOperator, TableWithJoins};

pub(super) fn register(frame: &mut Frame, from: &TableWithJoins) {
    for join in &from.joins {
        let condition = match &join.join_operator {
            JoinOperator::Join(JoinConstraint::On(expr))
            | JoinOperator::Inner(JoinConstraint::On(expr))
            | JoinOperator::Left(JoinConstraint::On(expr))
            | JoinOperator::LeftOuter(JoinConstraint::On(expr))
            | JoinOperator::Right(JoinConstraint::On(expr))
            | JoinOperator::RightOuter(JoinConstraint::On(expr))
            | JoinOperator::FullOuter(JoinConstraint::On(expr)) => expr,
            _ => continue,
        };
        // This address belongs to the borrowed AST and is used only in this visitor run.
        frame
            .on_conditions
            .insert(std::ptr::from_ref::<Expr>(condition) as usize, None);
    }
}

pub(super) fn begin(frame: &mut Frame, expr: &Expr) {
    let key = std::ptr::from_ref::<Expr>(expr) as usize;
    if frame.on_conditions.contains_key(&key) {
        let reads = ScopedReads::begin(frame);
        frame.on_conditions.insert(key, Some(reads));
    }
}

pub(super) fn finish(frame: &mut Frame, expr: &Expr) {
    let Some(Some(before)) = frame
        .on_conditions
        .remove(&(std::ptr::from_ref::<Expr>(expr) as usize))
    else {
        return;
    };
    before.finish(frame, Scope::resolve_reads);
}
