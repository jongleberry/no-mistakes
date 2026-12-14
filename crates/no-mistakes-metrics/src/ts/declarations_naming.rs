use oxc_ast::ast::{Expression, PropertyKey};
use oxc_span::GetSpan;

pub(super) fn is_anonymous_callable_or_class(mut expr: &Expression<'_>) -> bool {
    loop {
        expr = match expr {
            Expression::ParenthesizedExpression(i) => &i.expression,
            Expression::TSAsExpression(i) => &i.expression,
            Expression::TSSatisfiesExpression(i) => &i.expression,
            Expression::TSTypeAssertion(i) => &i.expression,
            Expression::TSNonNullExpression(i) => &i.expression,
            Expression::TSInstantiationExpression(i) => &i.expression,
            _ => break,
        };
    }
    match expr {
        Expression::ArrowFunctionExpression(_) => true,
        Expression::FunctionExpression(func) => func.id.is_none(),
        Expression::ClassExpression(class) => class.id.is_none(),
        _ => false,
    }
}

pub(super) fn property_key_name(key: &PropertyKey<'_>, source: &str) -> Option<String> {
    key.static_name()
        .and_then(|name| name.into_cow_str())
        .map(std::borrow::Cow::into_owned)
        .or_else(|| {
            let span = key.span();
            let trimmed = source.get(span.start as usize..span.end as usize)?.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        })
}
