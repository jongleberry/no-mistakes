use super::super::super::literals::unwrap_ast;
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

pub(super) fn walk_item_guard(
    flow: &FlowIndex,
    test: &Expression<'_>,
    consequent: bool,
    on_ident: &mut impl FnMut(u32, bool),
) {
    match unwrap_ast(test) {
        Expression::LogicalExpression(l) => {
            if (consequent && l.operator == LogicalOperator::And)
                || (!consequent && l.operator == LogicalOperator::Or)
            {
                walk_item_guard(flow, &l.left, consequent, on_ident);
                walk_item_guard(flow, &l.right, consequent, on_ident);
            }
        }
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
            walk_item_guard(flow, &u.argument, !consequent, on_ident);
        }
        Expression::BinaryExpression(b) => {
            let (is_ne, strict) = match b.operator {
                BinaryOperator::Inequality => (true, false),
                BinaryOperator::StrictInequality => (true, true),
                BinaryOperator::Equality => (false, false),
                BinaryOperator::StrictEquality => (false, true),
                _ => return,
            };
            let matches_absence = |side: &Expression<'_>| {
                if strict {
                    matches!(unwrap_ast(side), Expression::Identifier(id) if flow.timers.global_undefined(id))
                } else {
                    flow.absence_literal(side)
                }
            };
            let target = if matches_absence(&b.right) {
                &b.left
            } else if matches_absence(&b.left) {
                &b.right
            } else {
                return;
            };
            walk_item_guard(
                flow,
                target,
                if is_ne { consequent } else { !consequent },
                on_ident,
            );
        }
        Expression::CallExpression(call)
            if flow.timers.global(unwrap_ast(&call.callee), "Boolean") =>
        {
            if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
                walk_item_guard(flow, arg, consequent, on_ident);
            }
        }
        Expression::Identifier(id) => {
            if let Some(binding) = flow.timers.declaration(id) {
                on_ident(binding, consequent);
            }
        }
        _ => {}
    }
}

pub(super) fn matched_item_root<'s, 'a>(
    expr: &'s Expression<'a>,
) -> Option<&'s IdentifierReference<'a>> {
    match unwrap_ast(expr) {
        Expression::AwaitExpression(w) => matched_item_root(&w.argument),
        Expression::TSTypeAssertion(t) => matched_item_root(&t.expression),
        Expression::Identifier(id) => Some(id),
        Expression::StaticMemberExpression(m) => matched_item_root(&m.object),
        Expression::ComputedMemberExpression(m) => matched_item_root(&m.object),
        Expression::ChainExpression(chain) => {
            matched_item_root(chain.expression.as_member_expression()?.object())
        }
        _ => None,
    }
}

impl FlowIndex {
    pub(in crate::ts::flow) fn apply_item_guard(
        &mut self,
        test: &Expression<'_>,
        consequent: bool,
    ) {
        let mut actions = Vec::new();
        walk_item_guard(self, test, consequent, &mut |binding, keep| {
            actions.push((binding, keep));
        });
        let keys = &mut self.cursor_flow.keys;
        for (binding, keep) in actions {
            if keep {
                if let Some(calls) = keys.remove(&KeySlot::PendingItem(binding)) {
                    keys.insert(KeySlot::MatchedItem(binding), calls);
                }
            } else {
                keys.remove(&KeySlot::PendingItem(binding));
                keys.remove(&KeySlot::MatchedItem(binding));
            }
        }
    }

    pub(in crate::ts::flow) fn returned_matched_item_calls(
        &self,
        expr: &Expression<'_>,
    ) -> Vec<usize> {
        matched_item_root(expr)
            .and_then(|id| self.timers.declaration(id))
            .and_then(|b| self.cursor_flow.keys.get(&KeySlot::MatchedItem(b)))
            .cloned()
            .unwrap_or_default()
    }

    pub(in crate::ts::flow) fn credit_matched_item_return(&mut self, value: &Expression<'_>) {
        for call in self.returned_matched_item_calls(value) {
            if let Some(state) = self.mutations.get_mut(&call) {
                state.pass_key();
            }
        }
    }
}
