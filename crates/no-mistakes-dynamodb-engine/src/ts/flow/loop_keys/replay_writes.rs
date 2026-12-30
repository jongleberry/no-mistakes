use super::super::super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BlockStatement, Expression, ForInStatement,
    ForOfStatement, IdentifierReference, MemberExpression, UnaryExpression, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use rustc_hash::FxHashSet;

struct TargetBindings<'a> {
    flow: &'a FlowIndex,
    out: &'a mut FxHashSet<u32>,
}

impl<'a> Visit<'a> for TargetBindings<'_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(b) = self.flow.timers.binding_at(id.span.start) {
            self.out.insert(b);
        }
    }

    fn visit_expression(&mut self, _: &Expression<'a>) {}
    fn visit_member_expression(&mut self, member: &MemberExpression<'a>) {
        let mut cur = unwrap_ast(member.object());
        while let Some(inner) = cur.as_member_expression() {
            cur = unwrap_ast(inner.object());
        }
        if let Expression::Identifier(id) = cur {
            if let Some(b) = self.flow.timers.binding_at(id.span.start) {
                self.out.insert(b);
            }
        }
    }
}

pub(super) fn collect_target_bindings(
    flow: &FlowIndex,
    target: &AssignmentTarget<'_>,
    out: &mut FxHashSet<u32>,
) {
    TargetBindings { flow, out }.visit_assignment_target(target);
}

struct WrittenBindings<'a> {
    flow: &'a FlowIndex,
    out: FxHashSet<u32>,
}

impl<'a> Visit<'a> for WrittenBindings<'_> {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        collect_target_bindings(self.flow, &expr.left, &mut self.out);
        if let Some(member) = expr.left.as_member_expression() {
            self.record_member(member.object());
        }
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        if let Some(target) = stmt.left.as_assignment_target() {
            collect_target_bindings(self.flow, target, &mut self.out);
        }
        walk::walk_for_of_statement(self, stmt);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        if let Some(target) = stmt.left.as_assignment_target() {
            collect_target_bindings(self.flow, target, &mut self.out);
        }
        walk::walk_for_in_statement(self, stmt);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument
        {
            self.record(id.span.start);
        } else if let Some(member) = expr.argument.as_member_expression() {
            self.record_member(member.object());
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
        let mut cur = unwrap_ast(object);
        while let Some(member) = cur.as_member_expression() {
            cur = unwrap_ast(member.object());
        }
        if let Expression::Identifier(id) = cur {
            self.record(id.span.start);
        }
    }
}

pub(in crate::ts::flow) fn collect_written_bindings(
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
