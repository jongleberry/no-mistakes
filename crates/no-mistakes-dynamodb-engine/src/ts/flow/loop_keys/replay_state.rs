use super::super::super::literals::unwrap_ast;
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::Expression;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone)]
pub(super) struct KeyBinding {
    pub(super) call: usize,
    pub(super) exact: bool,
    /// Property names carrying `call` when this binding holds an object literal
    /// (e.g. `Some(vec![Some("key".into())])` for `{ size: 10, key }`).
    pub(super) props: Option<Vec<Option<String>>>,
}

impl KeyBinding {
    pub(super) fn exact(call: usize) -> Self {
        Self {
            call,
            exact: true,
            props: None,
        }
    }

    fn merge(&self, other: &Self) -> Self {
        let props = match (&self.props, &other.props) {
            (Some(a), Some(b)) => {
                let mut merged = a.clone();
                for name in b {
                    if !merged.contains(name) {
                        merged.push(name.clone());
                    }
                }
                Some(merged)
            }
            _ => None,
        };
        Self {
            call: self.call,
            exact: self.exact && other.exact,
            props,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct ReplayState {
    pub(super) keys: FxHashMap<KeySlot, KeyBinding>,
    pub(super) passed: FxHashSet<usize>,
    pub(super) absent: FxHashSet<usize>,
    pub(super) live: bool,
}

impl ReplayState {
    pub(super) fn join_with(&mut self, other: Self, tracked: &FxHashSet<usize>) {
        match (self.live, other.live) {
            (true, false) | (false, false) => {}
            (false, true) => *self = other,
            (true, true) => {
                let mut keys = FxHashMap::default();
                for (slot, kb) in &self.keys {
                    if let Some(okb) = other.keys.get(slot) {
                        if okb.call == kb.call {
                            keys.insert(slot.clone(), kb.merge(okb));
                        }
                    } else if other.absent.contains(&kb.call) {
                        keys.insert(slot.clone(), kb.clone());
                    }
                }
                for (slot, kb) in other.keys {
                    if !keys.contains_key(&slot)
                        && !self.keys.contains_key(&slot)
                        && self.absent.contains(&kb.call)
                    {
                        keys.insert(slot, kb);
                    }
                }
                let mut passed = FxHashSet::default();
                let mut absent = FxHashSet::default();
                for &call in tracked {
                    let s_abs = self.absent.contains(&call);
                    let o_abs = other.absent.contains(&call);
                    let s_ok = self.passed.contains(&call) || s_abs;
                    let o_ok = other.passed.contains(&call) || o_abs;
                    if s_abs && o_abs {
                        absent.insert(call);
                    } else if s_ok && o_ok {
                        passed.insert(call);
                    }
                }
                self.keys = keys;
                self.passed = passed;
                self.absent = absent;
            }
        }
    }
}

pub(super) fn replay_exact_key(
    flow: &FlowIndex,
    keys: &FxHashMap<KeySlot, KeyBinding>,
    expr: &Expression<'_>,
) -> Option<usize> {
    let val = flow.cursor_return_value(expr);
    if let Some(slot) = flow.static_prop_slot(val) {
        let kb = keys.get(&slot)?;
        return kb.exact.then_some(kb.call);
    }
    let Expression::Identifier(id) = unwrap_ast(val) else {
        return None;
    };
    let binding = flow.timers.declaration(id)?;
    let kb = keys.get(&KeySlot::Var(binding))?;
    kb.exact.then_some(kb.call)
}

pub(super) fn replay_presence_keys(
    flow: &FlowIndex,
    keys: &FxHashMap<KeySlot, KeyBinding>,
    expr: &Expression<'_>,
) -> Vec<usize> {
    if let Some(call) = replay_exact_key(flow, keys, expr) {
        return vec![call];
    }
    let Expression::Identifier(id) = unwrap_ast(flow.cursor_return_value(expr)) else {
        return Vec::new();
    };
    let Some(binding) = flow.timers.declaration(id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (slot, kb) in keys {
        if kb.exact && matches!(slot, KeySlot::Prop(b, _) if *b == binding) {
            out.push(kb.call);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub(super) fn replay_presence(
    flow: &FlowIndex,
    keys: &FxHashMap<KeySlot, KeyBinding>,
    test: &Expression<'_>,
) -> Option<(Vec<usize>, bool)> {
    match unwrap_ast(test) {
        Expression::UnaryExpression(expr) if expr.operator == UnaryOperator::LogicalNot => {
            let (calls, present) = replay_presence(flow, keys, &expr.argument)?;
            Some((calls, !present))
        }
        Expression::BinaryExpression(expr) => {
            let present = match expr.operator {
                BinaryOperator::Inequality | BinaryOperator::StrictInequality => true,
                BinaryOperator::Equality | BinaryOperator::StrictEquality => false,
                _ => return None,
            };
            let key = if flow.absence_literal(&expr.right) {
                &expr.left
            } else if flow.absence_literal(&expr.left) {
                &expr.right
            } else {
                return None;
            };
            let calls = replay_presence_keys(flow, keys, key);
            (!calls.is_empty()).then_some((calls, present))
        }
        Expression::CallExpression(call)
            if flow.timers.global(unwrap_ast(&call.callee), "Boolean") =>
        {
            replay_presence(flow, keys, call.arguments.first()?.as_expression()?)
        }
        other => {
            let calls = replay_presence_keys(flow, keys, other);
            (!calls.is_empty()).then_some((calls, true))
        }
    }
}

pub(super) fn split_logical_op(op: LogicalOperator) -> bool {
    op == LogicalOperator::And
}
