//! Which calls make up the value of an expression, so that waiting for it waits for them.

use super::ImportCollector;
use crate::fx::FxHashSet;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn collect_awaited_calls(
    expr: &Expression<'_>,
    promise_is_global: bool,
    out: &mut FxHashSet<(u32, u32)>,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => {
            out.insert((call.span.start, call.span.end));
            if let Some(receiver) = promise_chain_receiver(call) {
                collect_awaited_calls(receiver, promise_is_global, out);
            } else if promise_is_global {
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
            if logic.operator != oxc_syntax::operator::LogicalOperator::And {
                collect_awaited_calls(&logic.left, promise_is_global, out);
            }
            collect_awaited_calls(&logic.right, promise_is_global, out);
        }
        Expression::AssignmentExpression(assign) => {
            collect_awaited_calls(&assign.right, promise_is_global, out);
        }
        _ => {}
    }
}

/// The promise that a `.then`, `.catch` or `.finally` call continues.
pub(super) fn promise_chain_receiver<'b, 'a>(
    call: &'b CallExpression<'a>,
) -> Option<&'b Expression<'a>> {
    let member = unwrap_ts_wrappers(&call.callee).as_member_expression()?;
    let chains = !member.optional()
        && matches!(
            member.static_property_name().and_then(|name| name.as_str()),
            Some("then" | "catch" | "finally")
        );
    chains.then(|| member.object())
}

pub(super) fn promise_combinator(call: &CallExpression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    matches!(
        member.property.name.as_str(),
        "all" | "allSettled" | "any" | "race"
    ) && matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(id) if id.name == "Promise")
}

fn collect_promise_combinator_calls(call: &CallExpression<'_>, out: &mut FxHashSet<(u32, u32)>) {
    if !promise_combinator(call) {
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

impl ImportCollector {
    /// An arrow's expression body is its returned value. It is never inside a
    /// `finally`, so only a transaction callback can hold a client until it settles.
    pub(super) fn note_held_client_expression_body(&mut self, body: &Expression<'_>) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let promise_is_global = self.callee_binding_scope("Promise").is_none();
        collect_awaited_calls(
            body,
            promise_is_global,
            &mut self.value_flow.held_client.callback_joins,
        );
    }
}
