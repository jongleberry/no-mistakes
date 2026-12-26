//! Transaction callbacks passed to the configured library: inline (including
//! destructured `{ query }` parameters) or passed by name.

mod param;

use super::body::BodyWalker;
use super::body_calls::resolve_helper_callee;
use super::body_library::visit_options;
use super::library_built::{built, Built, Query};
use super::library_copy::copied;
use super::model::{ExecutorSlot, InventoryEffect};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};
use param::{
    bind_callback_param, can_bind_param, inline_executors, is_destructured_param,
    is_non_callback_value, resolve_query, uses_arguments, visit_args_quiet,
};

pub(super) fn is_opener(walker: &BodyWalker<'_, '_>, call: &CallExpression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id)
        if walker.ctx.openers.contains(id.name.as_str()))
}

pub(super) fn try_callback<'a>(
    walker: &mut BodyWalker<'a, '_>,
    call: &CallExpression<'a>,
    opener: bool,
) -> bool {
    let [first, second] = call.arguments.as_slice() else {
        return false;
    };
    let (Some(arg), Some(cb_expr)) = (first.as_expression(), second.as_expression()) else {
        return false;
    };
    let cb = unwrap_ts_wrappers(cb_expr);
    let parts = match cb {
        Expression::ArrowFunctionExpression(arrow) => Some((&arrow.params, Ok(&arrow.body))),
        Expression::FunctionExpression(function) => function
            .body
            .as_ref()
            .map(|body| (&function.params, Err(body))),
        _ => None,
    };
    if let Some((params, body)) = parts {
        return try_inline_callback(walker, call, arg, cb_expr.span(), params, body, opener);
    }
    if !opener || is_non_callback_value(cb) {
        return false;
    }
    try_named_callback(walker, call, arg, cb_expr, cb);
    true
}

fn mark_unfollowed<'a>(
    walker: &mut BodyWalker<'a, '_>,
    call: &CallExpression<'a>,
    arg: &Expression<'a>,
    many: Option<Vec<super::body::TrackedBinding>>,
    copies: Vec<super::body::TrackedBinding>,
    mark_inline: bool,
) {
    if let Some(bindings) = many {
        for binding in bindings {
            walker.mark_unresolved(binding, call.span);
        }
    } else {
        for binding in copies {
            walker.mark_unresolved(binding, call.span);
        }
        if mark_inline {
            for binding in inline_executors(walker, arg) {
                walker.mark_unresolved(binding, call.span);
            }
        }
    }
    visit_args_quiet(walker, call);
}

fn try_inline_callback<'a>(
    walker: &mut BodyWalker<'a, '_>,
    call: &CallExpression<'a>,
    arg: &Expression<'a>,
    cb_span: Span,
    params: &oxc_ast::ast::FormalParameters<'a>,
    body: Result<&ArrowFunctionBody<'a>, &oxc_allocator::Box<'a, oxc_ast::ast::FunctionBody<'a>>>,
    opener: bool,
) -> bool {
    if params.items.is_empty() && params.rest.is_none() {
        if opener && body.map_or_else(|block| !uses_arguments(block), |_| true) {
            visit_args_quiet(walker, call);
            return true;
        }
        return false;
    }
    let Some(first_param) = params.items.first() else {
        return false;
    };
    if !can_bind_param(&first_param.pattern) {
        return false;
    }
    let query = resolve_query(walker, arg);
    let copies = copied(walker, arg);
    match query {
        Query::One(binding) => {
            if is_destructured_param(&first_param.pattern) {
                walker.note_opened_destructured_cb(cb_span);
            } else {
                walker.note_opened_sql(cb_span);
            }
            visit_options(walker, arg);
            walker.push_scope();
            if let Some(init) = &first_param.initializer {
                walker.visit_expression(init);
            }
            bind_callback_param(walker, &first_param.pattern, binding);
            for param in params.items.iter().skip(1) {
                if let Some(init) = &param.initializer {
                    walker.visit_expression(init);
                }
                walker.record_shadowed_pattern(&param.pattern);
            }
            if let Some(rest) = &params.rest {
                walker.record_shadowed_pattern(&rest.rest.argument);
            }
            match body {
                Ok(body) => match body.as_expression() {
                    Some(expr) => walker.visit_quiet(expr),
                    None => {
                        if let ArrowFunctionBody::FunctionBody(block) = body {
                            walker.walk_statements(&block.statements);
                        }
                    }
                },
                Err(block) => walker.walk_statements(&block.statements),
            }
            walker.pop_scope();
        }
        Query::Many(bindings) => mark_unfollowed(walker, call, arg, Some(bindings), copies, false),
        Query::Missing => mark_unfollowed(walker, call, arg, None, copies, false),
    }
    true
}

fn try_named_callback<'a>(
    walker: &mut BodyWalker<'a, '_>,
    call: &CallExpression<'a>,
    arg: &Expression<'a>,
    cb_expr: &Expression<'a>,
    cb: &Expression<'a>,
) {
    let query = resolve_query(walker, arg);
    let copies = copied(walker, arg);
    match query {
        Query::One(binding) => {
            walker.note_opened_sql(call.span);
            visit_options(walker, arg);
            if let Some(callee) = resolve_helper_callee(walker, cb) {
                walker.helper.effects.push(InventoryEffect::ForwardCall {
                    origin: binding.origin,
                    call_span: (call.span.start, call.span.end),
                    gap: binding.gap,
                    callee: Some(callee),
                    target_slot: ExecutorSlot::Positional(0),
                    passthrough_options: false,
                });
            } else {
                walker.mark_unresolved(binding, call.span);
                walker.visit_quiet(cb_expr);
            }
        }
        Query::Many(bindings) => mark_unfollowed(walker, call, arg, Some(bindings), copies, true),
        Query::Missing => mark_unfollowed(walker, call, arg, None, copies, true),
    }
}

pub(super) fn mark_unread_opener<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    let has_callback = call.arguments.len() == 2
        && !call.arguments[1]
            .as_expression()
            .map(unwrap_ts_wrappers)
            .is_some_and(is_non_callback_value);
    for expr in call
        .arguments
        .iter()
        .filter_map(oxc_ast::ast::Argument::as_expression)
    {
        let built = built(walker, expr).cloned();
        for (_, binding) in built.iter().flat_map(Built::executors) {
            walker.mark_unresolved(binding.clone(), call.span);
        }
        if has_callback {
            for binding in inline_executors(walker, expr) {
                walker.mark_unresolved(binding, call.span);
            }
        }
    }
}
