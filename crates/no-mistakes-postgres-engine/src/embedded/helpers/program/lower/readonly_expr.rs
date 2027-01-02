//! Lowering of read-only expressions (`RegExp`, unary, `await`, `new`, callbacks).

use super::super::{Expr, Stmt};
use super::{expr, readonly, stmt, Scope};
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, Expression, FormalParameters, FunctionBody, UnaryOperator,
};
use oxc_span::GetSpan;

enum CallbackBody<'a, 'b> {
    Block(&'b FunctionBody<'a>),
    Expr(&'b Expression<'a>),
}

pub(super) fn lower(scope: &mut Scope<'_, '_>, node: &Expression<'_>) -> Expr {
    match node {
        Expression::RegExpLiteral(_) => Expr::ReadOnly(Vec::new()),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::Typeof => {
            Expr::Typeof(Box::new(expr::lower(scope, &unary.argument)))
        }
        Expression::UnaryExpression(unary) if is_pure_unary(unary.operator) => {
            Expr::ReadOnly(vec![expr::lower(scope, &unary.argument)])
        }
        Expression::AwaitExpression(await_expr) => {
            Expr::Await(Box::new(expr::lower(scope, &await_expr.argument)))
        }
        Expression::NewExpression(new_expr) if !readonly::has_spread(&new_expr.arguments) => {
            Expr::Method(
                Box::new(expr::lower(scope, &new_expr.callee)),
                expr::arguments(scope, &new_expr.arguments),
            )
        }
        Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => {
                callback(scope, &arrow.params, CallbackBody::Block(body))
            }
            other => other.as_expression().map_or(Expr::Opaque, |value| {
                callback(scope, &arrow.params, CallbackBody::Expr(value))
            }),
        },
        Expression::FunctionExpression(func) if !func.r#async && !func.generator => {
            func.body.as_ref().map_or(Expr::Opaque, |body| {
                callback(scope, &func.params, CallbackBody::Block(body))
            })
        }
        _ => Expr::Opaque,
    }
}

fn is_pure_unary(op: UnaryOperator) -> bool {
    use UnaryOperator as U;
    matches!(
        op,
        U::Void | U::UnaryPlus | U::UnaryNegation | U::BitwiseNot
    )
}

/// Lowers a non-async callback with simple identifier parameters.
fn callback(
    scope: &mut Scope<'_, '_>,
    params: &FormalParameters<'_>,
    body: CallbackBody<'_, '_>,
) -> Expr {
    if params.rest.is_some() {
        return Expr::Opaque;
    }
    let mut bound = Vec::with_capacity(params.items.len());
    for param in &params.items {
        let BindingPattern::BindingIdentifier(ident) = &param.pattern else {
            return Expr::Opaque;
        };
        let name = ident.name.to_string();
        if scope.is_declared(&name) || bound.contains(&name) {
            return Expr::Opaque;
        }
        bound.push(name);
    }
    let mark = scope.declared.len();
    let mut names = Vec::with_capacity(params.items.len());
    let mut defaults = Vec::new();
    for (param, name) in params.items.iter().zip(bound) {
        if let Some(init) = &param.initializer {
            defaults.push(Stmt::Let(name.clone(), expr::lower(scope, init)));
        } else {
            names.push(name.clone());
        }
        scope.declared.push(name);
    }
    let lowered = match body {
        CallbackBody::Block(block) => stmt::block(scope, &block.statements),
        CallbackBody::Expr(value) => {
            let at = scope.mark(value.span());
            Some(vec![Stmt::Return(Some(expr::lower(scope, value)), at)])
        }
    };
    scope.declared.truncate(mark);
    lowered.map_or(Expr::Opaque, |mut stmts| {
        defaults.append(&mut stmts);
        Expr::Callback(names, defaults)
    })
}
