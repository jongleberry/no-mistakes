use crate::fx::FxHashSet;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn awaited_connect_span(init: &Expression<'_>) -> Option<(u32, u32)> {
    let Expression::AwaitExpression(await_expr) = unwrap_ts_wrappers(init) else {
        return None;
    };
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&await_expr.argument) else {
        return None;
    };
    if call.optional {
        return None;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || member.property.name != "connect" {
        return None;
    }
    Some((call.span.start, call.span.end))
}

pub(super) fn collect_awaited_calls(
    expr: &Expression<'_>,
    promise_is_global: bool,
    out: &mut FxHashSet<(u32, u32)>,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => {
            out.insert((call.span.start, call.span.end));
            if promise_is_global {
                collect_promise_combinator_calls(call, out);
            }
        }
        Expression::SequenceExpression(seq) => {
            if let Some(last) = seq.expressions.last() {
                collect_awaited_calls(last, promise_is_global, out);
            }
        }
        Expression::ConditionalExpression(cond) => {
            collect_awaited_calls(&cond.consequent, promise_is_global, out);
            collect_awaited_calls(&cond.alternate, promise_is_global, out);
        }
        Expression::LogicalExpression(logic) => {
            collect_awaited_calls(&logic.left, promise_is_global, out);
            collect_awaited_calls(&logic.right, promise_is_global, out);
        }
        Expression::AssignmentExpression(assign) => {
            collect_awaited_calls(&assign.right, promise_is_global, out);
        }
        _ => {}
    }
}

fn collect_promise_combinator_calls(call: &CallExpression<'_>, out: &mut FxHashSet<(u32, u32)>) {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    if !matches!(
        member.property.name.as_str(),
        "all" | "allSettled" | "any" | "race"
    ) {
        return;
    }
    if !matches!(
        unwrap_ts_wrappers(&member.object),
        Expression::Identifier(id) if id.name == "Promise"
    ) {
        return;
    }
    let Some(first_arg) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
        return;
    };
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(first_arg) else {
        return;
    };
    for element in &array.elements {
        if let Some(el_expr) = element.as_expression() {
            collect_awaited_calls(el_expr, true, out);
        }
    }
}
