//! `'WHERE ' + filters.join(' AND ')`: two clauses added as text.
use super::super::super::super::super::ScopeVisitor;
use super::super::super::super::{combine, Recovered, ValueKind};
use super::{clause, plain};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryExpression, BinaryOperator, Expression};

pub(super) fn recover(
    visitor: &ScopeVisitor<'_>,
    sum: &BinaryExpression<'_>,
    depth: u8,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    if !is_text(visitor, sum) {
        return None;
    }
    let mut left = clause(visitor, &sum.left, depth - 1, constraints)?;
    let mut right = clause(visitor, &sum.right, depth - 1, constraints)?;
    if !plain(&left) || !plain(&right) {
        return None;
    }
    for value in left.iter_mut().chain(&mut right) {
        value.value = ValueKind::Sql;
    }
    let mut versions = combine(left, right)?;
    for version in &mut versions {
        version.enumerated = true;
    }
    Some(versions)
}

/// Whether `+` joins text here. Without an operand that is surely a string it
/// can add two numbers.
pub(super) fn is_text(visitor: &ScopeVisitor<'_>, sum: &BinaryExpression<'_>) -> bool {
    sum.operator == BinaryOperator::Addition
        && (surely_string(visitor, &sum.left) || surely_string(visitor, &sum.right))
}

fn surely_string(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => true,
        Expression::CallExpression(call) => visitor.arrays.is_join(call.span),
        Expression::BinaryExpression(sum) => is_text(visitor, sum),
        Expression::ConditionalExpression(branch) => {
            surely_string(visitor, &branch.consequent) && surely_string(visitor, &branch.alternate)
        }
        _ => false,
    }
}
