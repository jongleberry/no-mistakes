use super::super::super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    AssignmentExpression, BlockStatement, Expression, UnaryExpression, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use rustc_hash::FxHashSet;

struct WrittenBindings<'a> {
    flow: &'a FlowIndex,
    out: FxHashSet<u32>,
}

impl<'a> Visit<'a> for WrittenBindings<'_> {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left {
            self.record(id.span.start);
        } else if let Some(member) = expr.left.as_member_expression() {
            self.record_member(member.object());
        }
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument
        {
            self.record(id.span.start);
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator.is_delete() {
            if let Some(member) = unwrap_ast(&expr.argument).as_member_expression() {
                self.record_member(member.object());
            }
        }
        walk::walk_unary_expression(self, expr);
    }
}

impl WrittenBindings<'_> {
    fn record(&mut self, start: u32) {
        if let Some(b) = self.flow.timers.binding_at(start) {
            self.out.insert(b);
        }
    }

    fn record_member(&mut self, object: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ast(object) {
            self.record(id.span.start);
        }
    }
}

pub(super) fn collect_written_bindings(
    flow: &FlowIndex,
    block: &BlockStatement<'_>,
) -> FxHashSet<u32> {
    let mut visitor = WrittenBindings {
        flow,
        out: FxHashSet::default(),
    };
    visitor.visit_block_statement(block);
    visitor.out
}
