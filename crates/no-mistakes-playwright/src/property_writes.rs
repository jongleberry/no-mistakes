use crate::playwright_config::{ast_nav, Property};
use oxc_ast::ast::{CallExpression, Expression};

/// For built-in property writers the first argument is the object modified.
/// A named sibling property cannot replace the property being tracked.
pub(crate) fn mutates(call: &CallExpression<'_>, key: &str) -> bool {
    let Some(method) = call.callee.get_inner_expression().as_member_expression() else {
        return false;
    };
    let Expression::Identifier(owner) = method.object().get_inner_expression() else {
        return false;
    };
    let name = method.static_property_name().and_then(|name| name.as_str());
    let mut sources = call.arguments.iter().skip(1);
    match (owner.name.as_str(), name) {
        ("Object", Some("assign" | "defineProperties")) => sources.any(|source| {
            let Some(Expression::ObjectExpression(object)) =
                source.as_expression().map(Expression::get_inner_expression)
            else {
                return true;
            };
            !matches!(
                ast_nav::lookup(object, &Default::default(), key),
                Property::Absent
            )
        }),
        ("Object" | "Reflect", Some("defineProperty"))
        | ("Reflect", Some("set" | "deleteProperty")) => {
            match sources
                .next()
                .and_then(|arg| arg.as_expression())
                .map(Expression::get_inner_expression)
            {
                Some(Expression::StringLiteral(literal)) => literal.value == key,
                _ => true,
            }
        }
        _ => false,
    }
}
