use super::expression::unwrap;
use super::StaticValue;
use oxc_ast::ast::Expression;

/// The text of a string literal, or of backticks without a placeholder.
pub(super) fn string_of(expression: &Expression<'_>) -> Option<String> {
    Some(match unwrap(expression) {
        Expression::StringLiteral(literal) => crate::ast::js_literal(literal).into_owned(),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            let quasi = template.quasis.first()?;
            quasi.value.cooked?;
            crate::ast::template_quasi_text(quasi).into_owned()
        }
        _ => return None,
    })
}

/// String literals reachable without reading any name.
pub(super) fn literal_leaves(expression: &Expression<'_>) -> Vec<StaticValue> {
    match unwrap(expression) {
        literal @ (Expression::StringLiteral(_) | Expression::TemplateLiteral(_)) => {
            string_of(literal)
                .map(StaticValue::plain)
                .into_iter()
                .collect()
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
