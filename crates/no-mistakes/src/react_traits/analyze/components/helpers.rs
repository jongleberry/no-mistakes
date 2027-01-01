use oxc_ast::ast::{Class, Expression};

pub(crate) fn is_class_component(c: &Class<'_>) -> bool {
    let Some(super_class) = c.heritage_expression() else {
        return false;
    };
    match super_class {
        Expression::Identifier(id) => id.name == "Component" || id.name == "PureComponent",
        Expression::StaticMemberExpression(m) => {
            matches!(&m.object, Expression::Identifier(obj) if obj.name == "React")
                && (m.property.name == "Component" || m.property.name == "PureComponent")
        }
        _ => false,
    }
}

/// `memo`, `React.memo`: the name of a React call without its `React.` prefix.
pub(crate) fn react_callee_name<'a>(expr: &'a Expression<'_>) -> Option<&'a str> {
    match expr {
        Expression::Identifier(id) => Some(id.name.as_ref()),
        Expression::StaticMemberExpression(m) if matches!(&m.object, Expression::Identifier(obj) if obj.name == "React") => {
            Some(m.property.name.as_ref())
        }
        _ => None,
    }
}

/// `memo`, `React.memo`, `forwardRef`, `lazy`, `dynamic`.
pub(crate) fn is_react_wrapper_callee(expr: &Expression<'_>) -> bool {
    matches!(
        react_callee_name(expr),
        Some("memo" | "forwardRef" | "lazy" | "dynamic")
    )
}

pub(crate) fn is_component_expr(expr: &Expression<'_>) -> bool {
    match expr {
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => true,
        Expression::CallExpression(call) => is_react_wrapper_callee(&call.callee),
        Expression::ParenthesizedExpression(p) => is_component_expr(&p.expression),
        _ => false,
    }
}

/// Normalize only direct wrapper arguments. Crossing a function boundary
/// would turn a class returned by a factory into the factory's render root.
pub(super) fn wrapped_class(call: &oxc_ast::ast::CallExpression<'_>) -> Option<oxc_span::Span> {
    let mut wrapper = call;
    while matches!(
        react_callee_name(&wrapper.callee),
        Some("memo" | "observer")
    ) {
        match wrapper
            .arguments
            .first()?
            .as_expression()?
            .get_inner_expression()
        {
            Expression::ClassExpression(class) if is_class_component(class) => {
                return Some(class.span)
            }
            Expression::CallExpression(inner) => wrapper = inner,
            _ => break,
        }
    }
    None
}
