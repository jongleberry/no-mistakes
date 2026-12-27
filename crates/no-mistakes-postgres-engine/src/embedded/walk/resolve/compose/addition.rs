use super::{static_fragment, EmbeddedSqlKind, ScopeVisitor};
use crate::embedded::placeholders::{count_placeholders, renumber_placeholders};
use crate::embedded::walk::imported::constants::identifier_piece;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression};

pub(in crate::embedded::walk::resolve) fn composed_sql(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
) -> Option<(String, EmbeddedSqlKind)> {
    let Expression::BinaryExpression(binary) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    if binary.operator != BinaryOperator::Addition {
        return None;
    }
    let left = operand(&binary.left, visitor)?;
    let right = operand(&binary.right, visitor)?;
    let right = renumber_placeholders(&right, count_placeholders(&left));
    Some((format!("{left}{right}"), EmbeddedSqlKind::Composed))
}

fn operand(expr: &Expression<'_>, visitor: &ScopeVisitor<'_>) -> Option<String> {
    static_fragment(expr, visitor).or_else(|| {
        let Expression::Identifier(ident) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        // Addition copies string text, just like an ordinary template hole.
        identifier_piece(visitor, ident)
    })
}
