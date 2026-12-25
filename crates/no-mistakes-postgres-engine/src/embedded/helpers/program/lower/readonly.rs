//! Lowering of read-only syntax (`try`, destructuring, callbacks, `JSON.stringify`).

use super::super::{Expr, Stmt};
use super::{compound, expr, stmt, Scope};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, CallExpression, Expression, FormalParameters,
    FunctionBody, ObjectPattern, StaticMemberExpression, TryStatement, UnaryOperator,
};
use oxc_span::GetSpan;

pub(super) fn is_pure_unary(op: UnaryOperator) -> bool {
    use UnaryOperator as U;
    matches!(
        op,
        U::Typeof | U::Void | U::UnaryPlus | U::UnaryNegation | U::BitwiseNot
    )
}

pub(super) fn has_spread(args: &[Argument<'_>]) -> bool {
    args.iter().any(|a| matches!(a, Argument::SpreadElement(_)))
}

pub(super) enum CallbackBody<'a, 'b> {
    Block(&'b FunctionBody<'a>),
    Expr(&'b Expression<'a>),
}

/// Lowers a non-async callback with simple identifier parameters.
pub(super) fn callback(
    scope: &mut Scope<'_, '_>,
    params: &FormalParameters<'_>,
    body: CallbackBody<'_, '_>,
) -> Expr {
    if params.rest.is_some() {
        return Expr::Opaque;
    }
    let mut names = Vec::with_capacity(params.items.len());
    for param in &params.items {
        let BindingPattern::BindingIdentifier(ident) = &param.pattern else {
            return Expr::Opaque;
        };
        let name = ident.name.to_string();
        if scope.is_declared(&name) || names.contains(&name) {
            return Expr::Opaque;
        }
        names.push(name);
    }
    let mark = scope.declared.len();
    scope.declared.extend(names.iter().cloned());
    let lowered = match body {
        CallbackBody::Block(block) => stmt::block(scope, &block.statements),
        CallbackBody::Expr(value) => {
            let at = scope.mark(value.span());
            Some(vec![Stmt::Return(Some(expr::lower(scope, value)), at)])
        }
    };
    scope.declared.truncate(mark);
    lowered.map_or(Expr::Opaque, |stmts| Expr::Callback(names, stmts))
}

/// Lowers `const/let { a, b: c = def } = path` into property `Stmt::Let`s.
pub(super) fn object_destructure(
    scope: &mut Scope<'_, '_>,
    pattern: &ObjectPattern<'_>,
    init: &Expression<'_>,
) -> Option<Vec<Stmt>> {
    if pattern.rest.is_some() || !is_pure_path(init) {
        return Some(vec![Stmt::Opaque]);
    }
    let mut entries = Vec::with_capacity(pattern.properties.len());
    for property in &pattern.properties {
        let Some(key) = compound::static_key(&property.key) else {
            return Some(vec![Stmt::Opaque]);
        };
        let (local, default) = match &property.value {
            BindingPattern::BindingIdentifier(ident) => (ident.name.to_string(), None),
            BindingPattern::AssignmentPattern(assign) => {
                let BindingPattern::BindingIdentifier(ident) = &assign.left else {
                    return Some(vec![Stmt::Opaque]);
                };
                (ident.name.to_string(), Some(&assign.right))
            }
            _ => return Some(vec![Stmt::Opaque]),
        };
        if scope.is_declared(&local) {
            return None;
        }
        entries.push((key, local, default));
    }
    let source = expr::lower(scope, init);
    let mut lowered = Vec::with_capacity(entries.len());
    for (key, local, default) in entries {
        let member = Expr::Member(Box::new(source.clone()), key);
        let value = match default {
            None => member,
            Some(def) => Expr::Cond(
                Box::new(Expr::Eq(
                    Box::new(member.clone()),
                    Box::new(Expr::Undefined),
                    true,
                    false,
                )),
                Box::new(expr::lower(scope, def)),
                Box::new(member),
            ),
        };
        scope.declared.push(local.clone());
        lowered.push((local, value));
    }
    Some(vec![Stmt::Destructure(lowered)])
}

pub(super) fn try_stmt(scope: &mut Scope<'_, '_>, statement: &TryStatement<'_>) -> Option<Stmt> {
    let try_body = stmt::block(scope, &statement.block.body)?;
    let (catch_param, catch_body) = match &statement.handler {
        None => (None, Vec::new()),
        Some(handler) => {
            let param = match &handler.param {
                None => None,
                Some(param) => {
                    let BindingPattern::BindingIdentifier(ident) = &param.pattern else {
                        return Some(Stmt::Opaque);
                    };
                    let name = ident.name.to_string();
                    if scope.is_declared(&name) {
                        return None;
                    }
                    Some(name)
                }
            };
            let mark = scope.declared.len();
            if let Some(name) = &param {
                scope.declared.push(name.clone());
            }
            let body = stmt::block(scope, &handler.body.body);
            scope.declared.truncate(mark);
            (param, body?)
        }
    };
    let finally_body = match &statement.finalizer {
        None => Vec::new(),
        Some(fin) => stmt::block(scope, &fin.body)?,
    };
    Some(Stmt::Try(try_body, catch_param, catch_body, finally_body))
}

/// Global `JSON.stringify(value[, null | undefined | literalKeys[, space]])`.
pub(super) fn is_json_stringify(
    scope: &Scope<'_, '_>,
    member: &StaticMemberExpression<'_>,
    call: &CallExpression<'_>,
) -> bool {
    let is_json = !call.optional
        && !member.optional
        && member.property.name == "stringify"
        && matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(id)
            if id.name == "JSON" && !scope.is_rebound("JSON"));
    if !is_json || has_spread(&call.arguments) {
        return false;
    }
    match call.arguments.get(1) {
        None => true,
        Some(arg) => arg.as_expression().is_some_and(safe_replacer),
    }
}

fn safe_replacer(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => id.name == "undefined",
        Expression::ArrayExpression(array) => array.elements.iter().all(|element| match element {
            ArrayExpressionElement::SpreadElement(_) => false,
            element => element.as_expression().is_some_and(|item| {
                matches!(
                    unwrap_ts_wrappers(item),
                    Expression::StringLiteral(_) | Expression::NumericLiteral(_)
                )
            }),
        }),
        _ => false,
    }
}

fn is_pure_path(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(_) => true,
        Expression::StaticMemberExpression(member) => is_pure_path(&member.object),
        _ => false,
    }
}
