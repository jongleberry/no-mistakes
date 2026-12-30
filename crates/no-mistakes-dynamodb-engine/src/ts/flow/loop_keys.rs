mod cursor_edges;
mod loops;
mod replay;
mod replay_args;
mod replay_cf;
mod replay_loops;
mod replay_state;
mod replay_visit;
mod replay_writes;
pub(in crate::ts::flow) use replay_writes::collect_written_bindings;

use super::super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, ForStatementLeft,
    VariableDeclarator,
};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
use rustc_hash::FxHashMap;

impl FlowIndex {
    pub(super) fn exact_carried_key_in(
        &self,
        keys: &FxHashMap<u32, usize>,
        value: &Expression<'_>,
    ) -> Option<usize> {
        let value = self.cursor_return_value(value);
        if let Some(call) = self.exact_key(value) {
            return Some(call);
        }
        let Expression::Identifier(id) = unwrap_ast(value) else {
            return None;
        };
        let binding = self.timers.declaration(id)?;
        keys.get(&binding).copied()
    }

    pub(in crate::ts::flow) fn exact_carried_key(&self, value: &Expression<'_>) -> Option<usize> {
        self.exact_carried_key_in(&self.cursor_flow.keys, value)
    }

    pub(super) fn carried_presence_test_in(
        &self,
        keys: &FxHashMap<u32, usize>,
        test: &Expression<'_>,
    ) -> Option<(usize, bool)> {
        match unwrap_ast(test) {
            Expression::UnaryExpression(expr) if expr.operator == UnaryOperator::LogicalNot => {
                let (call, present) = self.carried_presence_test_in(keys, &expr.argument)?;
                Some((call, !present))
            }
            Expression::BinaryExpression(expr) => {
                let present = match expr.operator {
                    BinaryOperator::Inequality | BinaryOperator::StrictInequality => true,
                    BinaryOperator::Equality | BinaryOperator::StrictEquality => false,
                    _ => return None,
                };
                let key = if self.absence_literal(&expr.right) {
                    &expr.left
                } else if self.absence_literal(&expr.left) {
                    &expr.right
                } else {
                    return None;
                };
                Some((self.exact_carried_key_in(keys, key)?, present))
            }
            Expression::CallExpression(call)
                if self.timers.global(unwrap_ast(&call.callee), "Boolean") =>
            {
                self.carried_presence_test_in(keys, call.arguments.first()?.as_expression()?)
            }
            test => Some((self.exact_carried_key_in(keys, test)?, true)),
        }
    }

    pub(in crate::ts) fn carried_presence_test(
        &self,
        test: &Expression<'_>,
    ) -> Option<(usize, bool)> {
        self.carried_presence_test_in(&self.cursor_flow.keys, test)
    }

    pub(in crate::ts) fn record_carried_decl(&mut self, decl: &VariableDeclarator<'_>) {
        if !self.cursor_flow.live {
            return;
        }
        let init_key = decl
            .init
            .as_ref()
            .and_then(|expr| self.exact_carried_key(expr));
        for id in decl.id.get_binding_identifiers() {
            let binding = self.timers.binding_id(id.span.start);
            self.cursor_flow.keys.remove(&binding);
        }
        match &decl.id {
            BindingPattern::BindingIdentifier(id) => {
                let binding = self.timers.binding_id(id.span.start);
                if let Some(call) = init_key {
                    if self.cursor_flow.can_track(binding) {
                        self.cursor_flow.keys.insert(binding, call);
                    }
                }
            }
            BindingPattern::ObjectPattern(pattern) => {
                let Some(Expression::Identifier(src)) = decl.init.as_ref().map(unwrap_ast) else {
                    return;
                };
                let Some(crate::flow_index::Binding::Call(call)) = self.binding(src.name.as_str())
                else {
                    return;
                };
                if self.ts_response_field(call, "LastEvaluatedKey").is_none() {
                    return;
                }
                for prop in &pattern.properties {
                    if super::super::literals::prop_key_name(&prop.key).as_deref()
                        == Some("LastEvaluatedKey")
                    {
                        if let BindingPattern::BindingIdentifier(id) = &prop.value {
                            let binding = self.timers.binding_id(id.span.start);
                            if self.cursor_flow.can_track(binding) {
                                self.cursor_flow.keys.insert(binding, call);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(in crate::ts) fn record_carried_assign(&mut self, expr: &AssignmentExpression<'_>) {
        if !self.cursor_flow.live {
            return;
        }
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
            return;
        };
        let Some(binding) = self.timers.binding_at(id.span.start) else {
            return;
        };
        if !expr.operator.is_assign() {
            self.cursor_flow.keys.remove(&binding);
            return;
        }
        match self.exact_carried_key(&expr.right) {
            Some(call) if self.cursor_flow.can_track(binding) => {
                self.cursor_flow.keys.insert(binding, call);
            }
            _ => {
                self.cursor_flow.keys.remove(&binding);
            }
        }
    }

    pub(in crate::ts) fn clear_carried_at(&mut self, start: u32) {
        if let Some(binding) = self.timers.binding_at(start) {
            self.cursor_flow.keys.remove(&binding);
        }
    }

    pub(in crate::ts) fn clear_carried_member(&mut self, object: &Expression<'_>) {
        let mut cur = unwrap_ast(object);
        while let Some(member) = cur.as_member_expression() {
            cur = unwrap_ast(member.object());
        }
        if let Expression::Identifier(id) = cur {
            if let Some(binding) = self.timers.binding_at(id.span.start) {
                if let Some(call) = self.cursor_flow.keys.remove(&binding) {
                    self.cursor_flow.keys.retain(|_, &mut c| c != call);
                }
            }
        }
    }

    pub(in crate::ts) fn clear_carried_for_left(&mut self, left: &ForStatementLeft<'_>) {
        if let ForStatementLeft::VariableDeclaration(decl) = left {
            for id in decl
                .declarations
                .iter()
                .flat_map(|d| d.id.get_binding_identifiers())
            {
                let binding = self.timers.binding_id(id.span.start);
                self.cursor_flow.keys.remove(&binding);
            }
        } else if let Some(target) = left.as_assignment_target() {
            self.write_pattern(target);
        }
    }
}
