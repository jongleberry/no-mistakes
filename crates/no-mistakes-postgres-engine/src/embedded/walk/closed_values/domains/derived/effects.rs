//! Whether a chain's callbacks can write: an assignment, an update, a call or
//! `new`, `delete`, `await` or `yield`, or a callback that is not an arrow.
//! A rejected chain with none of these only reads, so its root stays closed.
use super::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AwaitExpression, CallExpression, Expression, NewExpression,
    TaggedTemplateExpression, UnaryExpression, UnaryOperator, UpdateExpression, YieldExpression,
};
use oxc_ast_visit::{walk, Visit};

pub(in super::super) fn chain_has_effects(spread: &Expression<'_>) -> bool {
    let mut current = unwrap_ts_wrappers(spread);
    while let Expression::CallExpression(call) = current {
        let Some(Expression::ArrowFunctionExpression(arrow)) = call
            .arguments
            .first()
            .and_then(|argument| argument.as_expression())
            .map(unwrap_ts_wrappers)
        else {
            return true;
        };
        let mut found = Found(arrow.r#async || call.arguments.len() != 1);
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

struct Found(bool);
impl<'a> Visit<'a> for Found {
    fn visit_assignment_expression(&mut self, _: &AssignmentExpression<'a>) {
        self.0 = true;
    }
    fn visit_update_expression(&mut self, _: &UpdateExpression<'a>) {
        self.0 = true;
    }
    fn visit_call_expression(&mut self, _: &CallExpression<'a>) {
        self.0 = true;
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
