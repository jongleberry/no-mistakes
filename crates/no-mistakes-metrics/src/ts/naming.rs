//! Naming and expression-unwrapping helpers for TS/JS complexity collection.

use oxc_ast::ast::{Expression, PropertyKey};
use oxc_span::GetSpan;

pub(super) fn unwrap_function_expr<'a>(expr: &'a Expression<'a>) -> &'a Expression<'a> {
    let mut current = expr;
    loop {
        current = match current {
            Expression::ParenthesizedExpression(inner) => &inner.expression,
            Expression::TSAsExpression(inner) => &inner.expression,
            Expression::TSSatisfiesExpression(inner) => &inner.expression,
            Expression::TSTypeAssertion(inner) => &inner.expression,
            Expression::TSNonNullExpression(inner) => &inner.expression,
            Expression::TSInstantiationExpression(inner) => &inner.expression,
            _ => return current,
        };
    }
}

pub(super) fn is_anonymous_callable(expr: &Expression<'_>) -> bool {
    match unwrap_function_expr(expr) {
        Expression::ArrowFunctionExpression(_) => true,
        Expression::FunctionExpression(func) => func.id.is_none(),
        _ => false,
    }
}

pub(super) fn is_anonymous_class(expr: &Expression<'_>) -> bool {
    matches!(unwrap_function_expr(expr), Expression::ClassExpression(class) if class.id.is_none())
}

pub(super) fn property_key_name(key: &PropertyKey<'_>, source: &str) -> Option<String> {
    if let PropertyKey::StaticNumericLiteral(literal) | PropertyKey::NumericLiteral(literal) = key {
        return Some(literal.value.to_string());
    }
    if let Some(name) = key.static_name().and_then(|n| n.into_cow_str()) {
        return Some(name.into_owned());
    }
    let span = key.span();
    let raw = source.get(span.start as usize..span.end as usize)?;
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
