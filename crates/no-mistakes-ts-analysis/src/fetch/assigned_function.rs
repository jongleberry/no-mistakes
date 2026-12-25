use oxc_ast::ast::{Argument, Expression};

/// True when `init` is the function, or a named call whose first argument is
/// the function (`cache(async () => ...)`). A member call
/// (`store.subscribe(async () => ...)`) runs or keeps the function when the
/// module loads, so the fetch stays on the file. A nested call is not
/// evidence: the function may belong to the inner call, and a name passed
/// in is a binding the module can share.
pub(crate) fn binding_owns_function(init: &Expression<'_>) -> bool {
    let init = peel(init);
    function_expression(init) || call_wraps_function(init)
}

fn call_wraps_function(expr: &Expression<'_>) -> bool {
    let Expression::CallExpression(call) = expr else {
        return false;
    };
    matches!(peel(&call.callee), Expression::Identifier(_))
        && call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .is_some_and(|arg| function_expression(peel(arg)))
}

fn function_expression(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
}

fn peel<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expr {
            Expression::ParenthesizedExpression(inner) => expr = &inner.expression,
            Expression::TSAsExpression(inner) => expr = &inner.expression,
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            Expression::TSNonNullExpression(inner) => expr = &inner.expression,
            Expression::TSTypeAssertion(inner) => expr = &inner.expression,
            _ => return expr,
        }
    }
}
