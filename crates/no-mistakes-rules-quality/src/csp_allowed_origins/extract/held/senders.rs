//! Code that sends its value as a header whatever the name is, and meta tags.
use super::super::csp_strings::is_header_identifier;
use super::super::header_name::is_csp_header_name;
use super::names::trailing_name;
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, JSXAttributeItem, JSXAttributeName, JSXAttributeValue,
    JSXOpeningElement,
};
use oxc_span::{GetSpan, Span};

/// The value of `<meta httpEquiv="Content-Security-Policy" content={value} />`.
/// Browsers ignore a report-only policy in a tag.
pub(super) fn meta_policy(element: &JSXOpeningElement<'_>) -> Option<Span> {
    let attribute = |wanted: &[&str]| {
        element.attributes.iter().find_map(|item| match item {
            JSXAttributeItem::Attribute(attribute) => match &attribute.name {
                JSXAttributeName::Identifier(name)
                    if wanted.iter().any(|it| name.name.eq_ignore_ascii_case(it)) =>
                {
                    attribute.value.as_ref()
                }
                _ => None,
            },
            JSXAttributeItem::SpreadAttribute(_) => None,
        })
    };
    let JSXAttributeValue::StringLiteral(name) = attribute(&["httpEquiv", "http-equiv"])? else {
        return None;
    };
    let JSXAttributeValue::ExpressionContainer(content) = attribute(&["content"])? else {
        return None;
    };
    is_csp_header_name(&js_literal(name)).then(|| content.expression.span())
}

/// `res.setHeader(...)`, or `set`, `append` and `header` of something that holds
/// headers. Other objects, such as a `Map`, have methods of those names too.
pub(super) fn sets_header(call: &CallExpression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    match member.property.name.as_str() {
        "setHeader" | "appendHeader" => true,
        "set" | "append" | "header" => trailing_name(&member.object).is_some_and(|name| {
            is_header_identifier(name) || matches!(name, "res" | "response" | "reply")
        }),
        _ => false,
    }
}
