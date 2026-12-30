mod cursor_edges;
mod loops;
mod props;
mod replay;
mod replay_args;
mod replay_cf;
mod replay_loops;
mod replay_state;
mod replay_visit;
mod replay_writes;
pub(in crate::ts::flow) use replay_writes::collect_written_bindings;

use super::super::literals::unwrap_ast;
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, ForStatementLeft,
    VariableDeclarator,
};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
use rustc_hash::FxHashMap;

impl FlowIndex {
    pub(super) fn exact_carried_key_in(
        &self,
        keys: &FxHashMap<KeySlot, usize>,
        value: &Expression<'_>,
    ) -> Option<usize> {
        let value = self.cursor_return_value(value);
        if let Some(slot) = self.static_prop_slot(value) {
            if let Some(&call) = keys.get(&slot) {
                return Some(call);
            }
        }
        if let Some(call) = self.exact_key(value) {
            return Some(call);
        }
        let Expression::Identifier(id) = unwrap_ast(value) else {
            return None;
        };
        let binding = self.timers.declaration(id)?;
        keys.get(&KeySlot::Var(binding)).copied()
    }

    pub(in crate::ts::flow) fn exact_carried_key(&self, value: &Expression<'_>) -> Option<usize> {
        self.exact_carried_key_in(&self.cursor_flow.keys, value)
    }

    pub(super) fn carried_presence_test_in(
        &self,
        keys: &FxHashMap<KeySlot, usize>,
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
            self.cursor_flow.clear_var(binding);
        }
        match &decl.id {
            BindingPattern::BindingIdentifier(id) => {
                let binding = self.timers.binding_id(id.span.start);
                if let Some(call) = init_key {
                    if self.cursor_flow.can_track(binding) {
                        self.cursor_flow.keys.insert(KeySlot::Var(binding), call);
                    }
                } else if let Some(call) = props::response_call(self.binding(id.name.as_str())) {
                    self.seed_carried_response(binding, call);
                } else if let Some(Expression::ObjectExpression(obj)) =
                    decl.init.as_ref().map(unwrap_ast)
                {
                    self.seed_carried_object(binding, obj);
                }
            }
            BindingPattern::ObjectPattern(pattern) => {
                let Some(Expression::Identifier(src)) = decl.init.as_ref().map(unwrap_ast) else {
                    return;
                };
                let Some(Binding::Call(call)) = self.binding(src.name.as_str()) else {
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
                                self.cursor_flow.keys.insert(KeySlot::Var(binding), call);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(in crate::ts) fn record_carried_assign(
        &mut self,
        expr: &AssignmentExpression<'_>,
        value: Option<Binding>,
    ) {
        if !self.cursor_flow.live {
            return;
        }
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
            return;
        };
        let Some(binding) = self.timers.binding_at(id.span.start) else {
            return;
        };
        let rhs_key = expr
            .operator
            .is_assign()
            .then(|| self.exact_carried_key(&expr.right))
            .flatten();
        self.cursor_flow.clear_var(binding);
        if !expr.operator.is_assign() {
            return;
        }
        if let Some(call) = rhs_key {
            if self.cursor_flow.can_track(binding) {
                self.cursor_flow.keys.insert(KeySlot::Var(binding), call);
            }
        } else if let Some(call) = props::response_call(value) {
            self.seed_carried_response(binding, call);
        } else if let Expression::ObjectExpression(obj) = unwrap_ast(&expr.right) {
            self.seed_carried_object(binding, obj);
        }
    }

    pub(in crate::ts) fn clear_carried_at(&mut self, start: u32) {
        if let Some(binding) = self.timers.binding_at(start) {
            self.cursor_flow.clear_var(binding);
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
                self.cursor_flow.clear_var(binding);
            }
        } else if let Some(target) = left.as_assignment_target() {
            self.write_pattern(target);
        }
    }
}
