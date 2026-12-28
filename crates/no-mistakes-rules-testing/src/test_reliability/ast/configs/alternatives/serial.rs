use no_mistakes_ts_facts::{ast::js_literal, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::ast::Expression;

pub(in super::super) fn workers(value: &Expression<'_>) -> Option<bool> {
    match value {
        Expression::NumericLiteral(number) => Some(number.value == 1.0),
        Expression::StringLiteral(_) => Some(false),
        Expression::Identifier(id) if id.name == "undefined" => Some(false),
        _ => None,
    }
}

pub(in super::super) fn literal_name<'a>(
    value: &'a Expression<'a>,
) -> Option<std::borrow::Cow<'a, str>> {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(name) => Some(js_literal(name)),
        _ => None,
    }
}
