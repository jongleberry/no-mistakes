use crate::ast;
use oxc_ast::ast::{Expression, PropertyKey};

pub(in crate::integration_tests) fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) | PropertyKey::StringLiteral(literal) => {
            Some(crate::ast::js_literal(literal).into_owned())
        }
        _ => None,
    }
}

pub(in crate::integration_tests) fn optional_string(
    expression: &Expression<'_>,
    source: &str,
) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => Some(crate::ast::js_literal(literal).into_owned()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            Some(ast::template_literal_text(template, source))
        }
        Expression::ParenthesizedExpression(parenthesized) => {
            optional_string(&parenthesized.expression, source)
        }
        _ => None,
    }
}

pub(in crate::integration_tests) fn required_string(
    expression: &Expression<'_>,
    source: &str,
    name: &str,
) -> anyhow::Result<String> {
    optional_string(expression, source)
        .ok_or_else(|| anyhow::anyhow!("expected string literal for {name}"))
}
