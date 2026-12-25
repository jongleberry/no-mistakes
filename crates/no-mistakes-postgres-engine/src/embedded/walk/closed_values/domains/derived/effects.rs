//! Whether a chain's callbacks can write: an assignment, an update, a call or
//! `new`, `delete`, `throw`, `await` or `yield`, or a callback that is not an arrow.
//! A rejected chain with none of these only reads, so its root stays closed.
use no_mistakes_ts_facts::derived_arrays::object_read;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AwaitExpression, CallExpression, Expression, NewExpression,
    TaggedTemplateExpression, ThrowStatement, UnaryExpression, UnaryOperator, UpdateExpression,
    YieldExpression,
};
use oxc_ast_visit::{walk, Visit};

/// Chain links that return a new array, so a write through the result never
/// reaches the receiver's own slots.
pub(super) const COPYING: [&str; 5] = ["map", "flatMap", "filter", "slice", "concat"];
/// Links that reorder their receiver in place. Without a comparator they run no
/// callback, and a chain allows them only on a copy.
pub(super) const IN_PLACE: [&str; 2] = ["sort", "reverse"];
/// Links that take no callback, so they cannot write through an element.
const NO_CALLBACK: [&str; 4] = ["slice", "concat", "sort", "reverse"];

pub(in super::super) fn chain_has_effects(spread: &Expression<'_>) -> bool {
    chain_has_other_effects(spread, &|_| false)
}

/// Whether the callbacks do more than call functions `known` to have no effects.
pub(in super::super) fn chain_has_other_effects(
    spread: &Expression<'_>,
    known: &dyn Fn(&CallExpression<'_>) -> bool,
) -> bool {
    let mut current = unwrap_ts_wrappers(spread);
    while let Expression::CallExpression(call) = current {
        // `Object.keys(o)` and `Object.values(o)` run no callback.
        if object_read(call).is_some() {
            return false;
        }
        if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
            if NO_CALLBACK.contains(&member.property.name.as_str()) {
                current = unwrap_ts_wrappers(&member.object);
                continue;
            }
        }
        let Some(Expression::ArrowFunctionExpression(arrow)) = call
            .arguments
            .first()
            .and_then(|argument| argument.as_expression())
            .map(unwrap_ts_wrappers)
        else {
            return true;
        };
        let mut found = Found(arrow.r#async || call.arguments.len() != 1, known);
        found.visit_arrow_function_expression(arrow);
        if found.0 {
            return true;
        }
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return true;
        };
        current = unwrap_ts_wrappers(&member.object);
    }
    false
}

/// Whether a callback in the chain can reach the array it runs over: a callback
/// that is not an arrow, or an arrow with a third parameter or a rest
/// parameter, is handed the receiver and can write to it even when its
/// elements are strings.
pub(in super::super) fn chain_reaches_receiver(spread: &Expression<'_>) -> bool {
    let mut current = unwrap_ts_wrappers(spread);
    while let Expression::CallExpression(call) = current {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return true;
        };
        if !NO_CALLBACK.contains(&member.property.name.as_str()) {
            match call
                .arguments
                .first()
                .and_then(|argument| argument.as_expression())
                .map(unwrap_ts_wrappers)
            {
                Some(Expression::ArrowFunctionExpression(arrow))
                    if arrow.params.items.len() < 3 && arrow.params.rest.is_none() => {}
                _ => return true,
            }
        }
        current = unwrap_ts_wrappers(&member.object);
    }
    false
}

struct Found<'k>(bool, &'k dyn Fn(&CallExpression<'_>) -> bool);
impl<'a> Visit<'a> for Found<'_> {
    fn visit_assignment_expression(&mut self, _: &AssignmentExpression<'a>) {
        self.0 = true;
    }
    fn visit_update_expression(&mut self, _: &UpdateExpression<'a>) {
        self.0 = true;
    }
    // A thrown element reaches a catch that can write it.
    fn visit_throw_statement(&mut self, _: &ThrowStatement<'a>) {
        self.0 = true;
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if (self.1)(call) {
            walk::walk_call_expression(self, call);
        } else {
            self.0 = true;
        }
    }
    fn visit_new_expression(&mut self, _: &NewExpression<'a>) {
        self.0 = true;
    }
    fn visit_tagged_template_expression(&mut self, _: &TaggedTemplateExpression<'a>) {
        self.0 = true;
    }
    fn visit_await_expression(&mut self, _: &AwaitExpression<'a>) {
        self.0 = true;
    }
    fn visit_yield_expression(&mut self, _: &YieldExpression<'a>) {
        self.0 = true;
    }
    fn visit_unary_expression(&mut self, u: &UnaryExpression<'a>) {
        if u.operator == UnaryOperator::Delete {
            self.0 = true;
        } else {
            walk::walk_unary_expression(self, u);
        }
    }
}
