use oxc_ast::ast::{Expression, TemplateLiteral};

/// The value of a string literal, or of a template without substitutions.
pub(super) fn static_value(expression: &Expression<'_>) -> Option<(u32, String)> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => {
            Some((literal.span.start, literal.value.display().to_string()))
        }
        Expression::TemplateLiteral(template) => template_value(template),
        _ => None,
    }
}

pub(super) fn template_value(template: &TemplateLiteral<'_>) -> Option<(u32, String)> {
    let (true, Some(quasi)) = (template.expressions.is_empty(), template.quasis.first()) else {
        return None;
    };
    // Only a tagged template can have no cooked value; its tag still sees the raw text.
    let value = quasi.value.cooked.map_or_else(
        || quasi.value.raw.to_string(),
        |cooked| cooked.display().to_string(),
    );
    Some((template.span.start, value))
}
