use super::super::super::literals::{prop_key_name, unwrap_ast};
use super::replay::BackEdgeReplay;
use super::replay_state::{replay_exact_key, replay_presence, split_logical_op, KeyBinding};
use crate::flow_index::cursor_loop::KeySlot;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::Visit;

type Entries = Vec<(Option<String>, Vec<usize>, bool)>;

impl BackEdgeReplay<'_> {
    pub(super) fn eval_arg_keys(&mut self, expr: &Expression<'_>) -> Vec<usize> {
        let val = unwrap_ast(expr);
        if let Some(slot) = self.flow.static_prop_slot(val) {
            return self
                .state
                .keys
                .get(&slot)
                .map(|kb| kb.call)
                .into_iter()
                .collect();
        }
        match val {
            Expression::Identifier(id) => self
                .flow
                .timers
                .declaration(id)
                .and_then(|b| self.state.keys.get(&KeySlot::Var(b)))
                .map(|kb| kb.call)
                .into_iter()
                .collect(),
            Expression::ObjectExpression(obj) => {
                let mut entries = Entries::new();
                self.eval_object_entries(obj, &mut entries);
                entries.into_iter().flat_map(|(_, v, _)| v).collect()
            }
            Expression::LogicalExpression(logical) => {
                let left = self.eval_arg_keys(&logical.left);
                let tested = replay_presence(self.flow, &self.state.keys, &logical.left);
                let (truthy, falsy) = self.split_test(&logical.left);
                let is_and = split_logical_op(logical.operator);
                let (run, skip) = if is_and {
                    (truthy, falsy)
                } else {
                    (falsy, truthy)
                };
                self.state = run;
                let mut right = self.eval_arg_keys(&logical.right);
                self.state.join_with(skip, &self.tracked);
                if is_and {
                    right.retain(|&call| tested == Some((call, true)));
                    right
                } else {
                    left
                }
            }
            Expression::ConditionalExpression(cond) => {
                self.visit_expression(&cond.test);
                let tested = replay_presence(self.flow, &self.state.keys, &cond.test);
                let (truthy, falsy) = self.split_test(&cond.test);
                self.state = truthy;
                let then = self.eval_arg_keys(&cond.consequent);
                let after_then = std::mem::replace(&mut self.state, falsy);
                let other = self.eval_arg_keys(&cond.alternate);
                self.state.join_with(after_then, &self.tracked);
                let mut out: Vec<_> = then
                    .iter()
                    .copied()
                    .filter(|call| other.contains(call) || tested == Some((*call, true)))
                    .collect();
                out.extend(
                    other
                        .into_iter()
                        .filter(|call| tested == Some((*call, false)) && !then.contains(call)),
                );
                out
            }
            _ => {
                self.visit_expression(val);
                Vec::new()
            }
        }
    }

    pub(super) fn eval_object_key(
        &mut self,
        obj: &ObjectExpression<'_>,
    ) -> (Option<KeyBinding>, Vec<(String, usize)>) {
        let mut entries = Entries::new();
        self.eval_object_entries(obj, &mut entries);
        let mut prop_keys = Vec::new();
        for (name, calls, exact) in &entries {
            match (name, calls.as_slice(), *exact) {
                (Some(prop), [call], true) => prop_keys.push((prop.clone(), *call)),
                (None, _, _) => prop_keys.clear(),
                _ => {}
            }
        }
        let Some(first) = entries.iter().flat_map(|(_, v, _)| v).next().copied() else {
            return (None, prop_keys);
        };
        if !entries.iter().flat_map(|(_, v, _)| v).all(|&c| c == first) {
            return (None, prop_keys);
        }
        let mut props = Vec::new();
        for (name, v, _) in entries {
            if v.contains(&first) && !props.contains(&name) {
                props.push(name);
            }
        }
        let kb = KeyBinding {
            call: first,
            exact: false,
            props: Some(props),
        };
        (Some(kb), prop_keys)
    }

    fn eval_object_entries(&mut self, obj: &ObjectExpression<'_>, entries: &mut Entries) {
        for entry in &obj.properties {
            let (key, value, exact) = match entry {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Expression::ObjectExpression(inner) = unwrap_ast(&spread.argument) {
                        self.eval_object_entries(inner, entries);
                        continue;
                    }
                    if let Expression::Identifier(id) = unwrap_ast(&spread.argument) {
                        if let Some(kb) = self
                            .flow
                            .timers
                            .declaration(id)
                            .and_then(|b| self.state.keys.get(&KeySlot::Var(b)))
                        {
                            if let Some(props) = kb.props.clone() {
                                let call = kb.call;
                                for name in props {
                                    if let Some(ref n) = name {
                                        entries.retain(|(other, _, _)| other.as_ref() != Some(n));
                                    }
                                    entries.push((name, vec![call], false));
                                }
                                continue;
                            }
                        }
                    }
                    (None, Some(&spread.argument), false)
                }
                ObjectPropertyKind::ObjectProperty(prop) => {
                    if prop.key.is_computed() {
                        self.visit_property_key(&prop.key);
                    }
                    let exact =
                        replay_exact_key(self.flow, &self.state.keys, &prop.value).is_some();
                    (prop_key_name(&prop.key), Some(&prop.value), exact)
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    if method.key.is_computed() {
                        self.visit_property_key(&method.key);
                    }
                    (prop_key_name(&method.key), None, false)
                }
            };
            let carried = value.map(|v| self.eval_arg_keys(v));
            // Only a known property name definitely replaces an earlier entry;
            // an unknown spread or computed key preserves prior entries.
            if let Some(ref name) = key {
                entries.retain(|(other, _, _)| other.as_ref() != Some(name));
            }
            if let Some(carried) = carried {
                entries.push((key, carried, exact));
            }
        }
    }

    pub(super) fn eval_single_key(&mut self, expr: &Expression<'_>) -> Option<KeyBinding> {
        if let Some(call) = replay_exact_key(self.flow, &self.state.keys, expr) {
            return Some(KeyBinding::exact(call));
        }
        if let Expression::Identifier(id) = unwrap_ast(expr) {
            return self
                .flow
                .timers
                .declaration(id)
                .and_then(|b| self.state.keys.get(&KeySlot::Var(b)).cloned());
        }
        if let Expression::ObjectExpression(obj) = unwrap_ast(expr) {
            return self.eval_object_key(obj).0;
        }
        let carried = self.eval_arg_keys(expr);
        let first = *carried.first()?;
        carried.iter().all(|&c| c == first).then_some(KeyBinding {
            call: first,
            exact: false,
            props: None,
        })
    }
}
