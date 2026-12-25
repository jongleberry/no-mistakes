//! Whether a top-level function returns its argument later.
//! Object methods are not read: `store.subscribe` can return the listener
//! and still run or keep it while the module loads.

use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, CallExpression, Expression, FormalParameters, FunctionBody,
    Statement,
};

pub(super) fn value_defers(expr: &Expression<'_>) -> bool {
    match expr.get_inner_expression() {
        Expression::FunctionExpression(func) => function_defers(&func.params, func.body.as_deref()),
        Expression::ArrowFunctionExpression(arrow) => arrow_defers(arrow),
        _ => false,
    }
}

pub(super) fn function_defers(
    params: &FormalParameters<'_>,
    body: Option<&FunctionBody<'_>>,
) -> bool {
    let Some(param) = first_param(params) else {
        return false;
    };
    body.is_some_and(|body| returns_deferred(&body.statements, param))
}

fn arrow_defers(arrow: &oxc_ast::ast::ArrowFunctionExpression<'_>) -> bool {
    let Some(param) = first_param(&arrow.params) else {
        return false;
    };
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => returns_deferred(&body.statements, param),
        body => body
            .as_expression()
            .is_some_and(|expr| expr_defers(expr, param)),
    }
}

fn first_param<'a>(params: &'a FormalParameters<'a>) -> Option<&'a str> {
    let param = params.items.first()?;
    if param.initializer.is_some() {
        return None;
    }
    match &param.pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

/// A return of the argument, or of a function which calls or returns it.
/// Returning a call of the argument runs it while the module loads.
fn returns_deferred(statements: &[Statement<'_>], param: &str) -> bool {
    let mut returned = false;
    for stmt in statements {
        match stmt {
            Statement::EmptyStatement(_) => {}
            Statement::ReturnStatement(ret) => {
                if !ret
                    .argument
                    .as_ref()
                    .is_some_and(|arg| expr_defers(arg, param))
                {
                    return false;
                }
                returned = true;
            }
            _ => return false,
        }
    }
    returned
}

fn expr_defers(expr: &Expression<'_>, param: &str) -> bool {
    match expr.get_inner_expression() {
        Expression::Identifier(id) => id.name == param,
        Expression::ArrowFunctionExpression(arrow) => arrow_uses(arrow, param),
        Expression::FunctionExpression(func) => func
            .body
            .as_deref()
            .is_some_and(|body| direct_uses(&body.statements, param)),
        _ => false,
    }
}

fn arrow_uses(arrow: &oxc_ast::ast::ArrowFunctionExpression<'_>, param: &str) -> bool {
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => direct_uses(&body.statements, param),
        body => body
            .as_expression()
            .is_some_and(|expr| uses_param(expr, param)),
    }
}

fn direct_uses(statements: &[Statement<'_>], param: &str) -> bool {
    let mut used = false;
    for stmt in statements {
        match stmt {
            Statement::EmptyStatement(_) => {}
            Statement::ReturnStatement(ret) => {
                if !ret
                    .argument
                    .as_ref()
                    .is_some_and(|arg| uses_param(arg, param))
                {
                    return false;
                }
                used = true;
            }
            Statement::ExpressionStatement(expr) => {
                if !uses_param(&expr.expression, param) {
                    return false;
                }
                used = true;
            }
            _ => return false,
        }
    }
    used
}

fn uses_param(expr: &Expression<'_>, param: &str) -> bool {
    match expr.get_inner_expression() {
        Expression::Identifier(id) => id.name == param,
        Expression::CallExpression(call) => callee_is(call, param),
        Expression::AwaitExpression(awaited) => uses_param(&awaited.argument, param),
        _ => false,
    }
}

fn callee_is(call: &CallExpression<'_>, param: &str) -> bool {
    matches!(
        call.callee.get_inner_expression(),
        Expression::Identifier(id) if id.name == param
    )
}
