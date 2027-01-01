use super::captures::VarDeclarations;
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BinaryExpression, CallExpression, Expression,
    UnaryExpression, UpdateExpression,
};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

impl VarDeclarations<'_> {
    pub(super) fn check_assignment_capture(&mut self, expr: &AssignmentExpression<'_>) {
        self.capture_target(&expr.left);
        if let Some(member) = expr.left.as_member_expression() {
            self.capture_member(member.object());
        } else if let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left {
            self.safe_obj_reads.insert(id.span.start);
            if !expr.operator.is_assign() || !super::is_fresh_object_init(self.flow, &expr.right) {
                if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                    self.flow.cursor_flow.escaped_objects.insert(binding);
                }
            }
        }
    }

    pub(super) fn check_update_capture(&mut self, expr: &UpdateExpression<'_>) {
        if self.nested_depth == 0 {
            return;
        }
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument
        {
            if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                self.flow.cursor_flow.captured_writes.insert(binding);
            }
        } else if let Some(member) = expr.argument.as_member_expression() {
            self.capture_member(member.object());
        }
    }

    pub(super) fn check_unary_capture(&mut self, expr: &UnaryExpression<'_>) {
        if expr.operator.is_delete() {
            if let Some(member) = unwrap_ast(&expr.argument).as_member_expression() {
                self.capture_member(member.object());
            }
        } else if matches!(
            expr.operator,
            UnaryOperator::LogicalNot | UnaryOperator::Typeof | UnaryOperator::Void
        ) {
            self.mark_bool_safe(&expr.argument);
        }
    }

    pub(super) fn mark_call_safe(&mut self, call: &CallExpression<'_>) {
        if self.flow.timers.global(unwrap_ast(&call.callee), "Boolean") {
            if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
                self.mark_bool_safe(arg);
            }
        }
    }

    pub(super) fn mark_bool_safe(&mut self, expr: &Expression<'_>) {
        match unwrap_ast(expr) {
            Expression::Identifier(id) => {
                self.safe_obj_reads.insert(id.span.start);
            }
            Expression::UnaryExpression(u)
                if matches!(
                    u.operator,
                    UnaryOperator::LogicalNot | UnaryOperator::Typeof | UnaryOperator::Void
                ) =>
            {
                self.mark_bool_safe(&u.argument);
            }
            Expression::LogicalExpression(l) => {
                self.mark_bool_safe(&l.left);
                self.mark_bool_safe(&l.right);
            }
            Expression::BinaryExpression(b) => self.mark_binary_safe(b, true),
            Expression::ConditionalExpression(c) => {
                self.mark_bool_safe(&c.test);
                self.mark_bool_safe(&c.consequent);
                self.mark_bool_safe(&c.alternate);
            }
            Expression::CallExpression(call) => self.mark_call_safe(call),
            _ => {}
        }
    }

    pub(super) fn mark_binary_safe(&mut self, b: &BinaryExpression<'_>, in_bool: bool) {
        match b.operator {
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality => {
                self.mark_bool_safe(&b.left);
                self.mark_bool_safe(&b.right);
            }
            BinaryOperator::Equality | BinaryOperator::Inequality
                if in_bool
                    || self.flow.absence_literal(&b.left)
                    || self.flow.absence_literal(&b.right) =>
            {
                self.mark_bool_safe(&b.left);
                self.mark_bool_safe(&b.right);
            }
            BinaryOperator::In => self.mark_bool_safe(&b.right),
            _ => {}
        }
    }
}
