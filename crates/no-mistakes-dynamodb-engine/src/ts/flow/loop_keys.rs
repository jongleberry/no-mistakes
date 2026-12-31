mod assign;
mod cursor_edges;
mod item_guard;
mod loops;
mod matched_items;
mod props;
mod replay;
mod replay_args;
mod replay_assign;
mod replay_cf;
mod replay_items;
mod replay_loops;
mod replay_state;
mod replay_visit;
mod replay_writes;
pub(in crate::ts::flow) use replay_writes::collect_written_bindings;

use super::super::literals::unwrap_ast;
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, ForStatementLeft};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
use rustc_hash::FxHashMap;

fn typeof_object_target<'s, 'a>(
    a: &'s Expression<'a>,
    b: &'s Expression<'a>,
) -> Option<&'s Expression<'a>> {
    match (unwrap_ast(a), unwrap_ast(b)) {
        (Expression::UnaryExpression(u), Expression::StringLiteral(s))
            if u.operator == UnaryOperator::Typeof && s.value.as_str() == Some("object") =>
        {
            Some(&u.argument)
        }
        _ => None,
    }
}

impl FlowIndex {
    pub(super) fn exact_carried_keys_in(
        &self,
        keys: &FxHashMap<KeySlot, Vec<usize>>,
        value: &Expression<'_>,
    ) -> Vec<usize> {
        let value = self.cursor_return_value(value);
        if let Some(slot) = self.static_prop_slot(value) {
            if let Some(calls) = keys.get(&slot) {
                if !calls.is_empty() {
                    return calls.clone();
                }
            }
        }
        if let Some(call) = self.exact_key(value) {
            return vec![call];
        }
        let Expression::Identifier(id) = unwrap_ast(value) else {
            return Vec::new();
        };
        self.timers
            .declaration(id)
            .and_then(|b| keys.get(&KeySlot::Var(b)))
            .cloned()
            .unwrap_or_default()
    }

    pub(in crate::ts::flow) fn exact_carried_keys(&self, value: &Expression<'_>) -> Vec<usize> {
        self.exact_carried_keys_in(&self.cursor_flow.keys, value)
    }

    pub(super) fn carried_presence_tests_in(
        &self,
        keys: &FxHashMap<KeySlot, Vec<usize>>,
        test: &Expression<'_>,
    ) -> Option<(Vec<usize>, bool)> {
        match unwrap_ast(test) {
            Expression::UnaryExpression(expr) if expr.operator == UnaryOperator::LogicalNot => {
                let (calls, present) = self.carried_presence_tests_in(keys, &expr.argument)?;
                Some((calls, !present))
            }
            Expression::BinaryExpression(expr) => {
                if expr.operator == BinaryOperator::In
                    && matches!(unwrap_ast(&expr.left), Expression::StringLiteral(s) if s.value.as_str() == Some("LastEvaluatedKey"))
                {
                    let Expression::Identifier(id) =
                        unwrap_ast(self.cursor_return_value(&expr.right))
                    else {
                        return None;
                    };
                    let binding = self.timers.declaration(id)?;
                    let calls = keys
                        .get(&KeySlot::Prop(binding, "LastEvaluatedKey".to_owned()))?
                        .clone();
                    return (!calls.is_empty()).then_some((calls, true));
                }
                let present = match expr.operator {
                    BinaryOperator::Inequality | BinaryOperator::StrictInequality => true,
                    BinaryOperator::Equality | BinaryOperator::StrictEquality => false,
                    _ => return None,
                };
                if let Some(target) = typeof_object_target(&expr.left, &expr.right)
                    .or_else(|| typeof_object_target(&expr.right, &expr.left))
                {
                    let calls = self.object_presence_keys_in(keys, target);
                    return (!calls.is_empty()).then_some((calls, !present));
                }
                let key = if self.absence_literal(&expr.right) {
                    &expr.left
                } else if self.absence_literal(&expr.left) {
                    &expr.right
                } else {
                    return None;
                };
                let calls = self.object_presence_keys_in(keys, key);
                (!calls.is_empty()).then_some((calls, present))
            }
            Expression::CallExpression(call)
                if self.timers.global(unwrap_ast(&call.callee), "Boolean") =>
            {
                self.carried_presence_tests_in(keys, call.arguments.first()?.as_expression()?)
            }
            test => {
                let calls = self.object_presence_keys_in(keys, test);
                (!calls.is_empty()).then_some((calls, true))
            }
        }
    }

    pub(in crate::ts) fn carried_presence_tests(
        &self,
        test: &Expression<'_>,
    ) -> Option<(Vec<usize>, bool)> {
        self.carried_presence_tests_in(&self.cursor_flow.keys, test)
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
                self.cursor_flow
                    .clear_var(self.timers.binding_id(id.span.start));
            }
        } else if let Some(target) = left.as_assignment_target() {
            self.write_pattern(target);
        }
    }
}
