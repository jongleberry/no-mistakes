//! A call into the configured library, inside a helper body.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_options::properties;
use super::model::{ExecutorOrigin, InventoryEffect};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrowFunctionBody, BindingPattern, CallExpression, Expression};
use oxc_ast_visit::Visit;

pub(super) fn library_call<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    if super::sql_text::passes_sql_text(call, walker.ctx.sql_constants) {
        record_sql_passed(walker, call);
    }
    if let [first, second] = call.arguments.as_slice() {
        if let (Some(arg), Some(Expression::ArrowFunctionExpression(callback))) =
            (first.as_expression(), second.as_expression())
        {
            let binding = match unwrap_ts_wrappers(arg) {
                Expression::ObjectExpression(obj) => properties(walker, obj).and_then(|fields| {
                    fields
                        .into_iter()
                        .find(|(k, _)| k == "query")
                        .map(|(_, b)| b)
                }),
                _ => resolve_tracked_expr(walker, arg).map(|mut b| {
                    if let ExecutorOrigin::Param(i) | ExecutorOrigin::Rest(i, _) = b.origin {
                        b.origin = ExecutorOrigin::ParamProp(i, "query".into());
                    }
                    b
                }),
            };
            if let (Some(binding), [param]) = (binding, callback.params.items.as_slice()) {
                if let BindingPattern::BindingIdentifier(id) = &param.pattern {
                    walker.push_scope();
                    walker.bind_in_scope(id.name.to_string(), ScopeBinding::Tracked(binding));
                    if let Some(expr) = callback.body.as_expression() {
                        walker.visit_quiet(expr);
                    } else if let ArrowFunctionBody::FunctionBody(block) = &callback.body {
                        walker.walk_statements(&block.statements);
                    }
                    walker.pop_scope();
                    return;
                }
            }
        }
    }
    for arg in &call.arguments {
        if let Some(expr) = arg.as_expression() {
            walker.visit_quiet(expr);
        } else {
            walker.visit_argument(arg);
        }
    }
}

// The library runs the caller's SQL on this executor, and the rule does not.
fn record_sql_passed<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    let mut executors: Vec<TrackedBinding> = Vec::new();
    for expr in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(obj) => executors.extend(
                properties(walker, obj)
                    .into_iter()
                    .flatten()
                    .map(|(_, binding)| binding),
            ),
            _ => executors.extend(resolve_tracked_expr(walker, expr)),
        }
    }
    for binding in executors {
        walker.helper.effects.push(InventoryEffect::UnreadUse {
            origin: binding.origin,
            call_span: (call.span.start, call.span.end),
            value: false,
        });
    }
}
