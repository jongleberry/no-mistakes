use super::expression::unwrap;
use super::StaticValue;
use oxc_ast::ast::Expression;

/// String literals reachable without reading any name.
pub(super) fn literal_leaves(expression: &Expression<'_>) -> Vec<StaticValue> {
    match unwrap(expression) {
        Expression::StringLiteral(literal) => {
            vec![StaticValue::plain(
                crate::ast::js_literal(literal).into_owned(),
            )]
        }
        Expression::ConditionalExpression(conditional) => {
            let mut values = literal_leaves(&conditional.consequent);
            values.extend(literal_leaves(&conditional.alternate));
            values
        }
        Expression::LogicalExpression(logical) => {
            let mut values = literal_leaves(&logical.left);
            values.extend(literal_leaves(&logical.right));
            values
        }
        _ => Vec::new(),
    }
}
