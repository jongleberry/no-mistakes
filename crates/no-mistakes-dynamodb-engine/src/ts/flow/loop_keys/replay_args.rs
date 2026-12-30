use super::super::super::literals::{prop_key_name, unwrap_ast};
use super::replay::BackEdgeReplay;
use super::replay_state::{replay_exact_key, replay_presence, split_logical_op, KeyBinding};
use crate::flow_index::cursor_loop::KeySlot;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::Visit;

type Entries = Vec<(Option<String>, Vec<usize>)>;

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
                entries.into_iter().flat_map(|(_, v)| v).collect()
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

    pub(super) fn seed_object_props(&mut self, binding: u32, obj: &ObjectExpression<'_>) {
        if !self.flow.cursor_flow.can_track_prop(binding) {
            return;
        }
        let mut entries = Entries::new();
        self.eval_object_entries(obj, &mut entries);
        for (name, calls) in entries {
            if let (Some(prop), [call]) = (name, calls.as_slice()) {
                self.state
                    .keys
                    .insert(KeySlot::Prop(binding, prop), KeyBinding::exact(*call));
            }
        }
    }

    fn eval_object_entries(&mut self, obj: &ObjectExpression<'_>, entries: &mut Entries) {
        for entry in &obj.properties {
            let (key, value) = match entry {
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
                                        entries.retain(|(other, _)| other.as_ref() != Some(n));
                                    }
                                    entries.push((name, vec![call]));
                                }
                                continue;
                            }
                        }
                    }
                    (None, Some(&spread.argument))
                }
                ObjectPropertyKind::ObjectProperty(prop) => {
                    if prop.key.is_computed() {
                        self.visit_property_key(&prop.key);
                    }
                    (prop_key_name(&prop.key), Some(&prop.value))
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    if method.key.is_computed() {
                        self.visit_property_key(&method.key);
                    }
                    (prop_key_name(&method.key), None)
                }
            };
            let carried = value.map(|v| self.eval_arg_keys(v));
            // Only a known property name definitely replaces an earlier entry;
            // an unknown spread or computed key preserves prior entries.
            if let Some(ref name) = key {
                entries.retain(|(other, _)| other.as_ref() != Some(name));
            }
            if let Some(carried) = carried {
                entries.push((key, carried));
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
            let mut entries = Entries::new();
            self.eval_object_entries(obj, &mut entries);
            let first = *entries.iter().flat_map(|(_, v)| v).next()?;
            if !entries.iter().flat_map(|(_, v)| v).all(|&c| c == first) {
                return None;
            }
            let mut props = Vec::new();
            for (name, v) in entries {
                if v.contains(&first) && !props.contains(&name) {
                    props.push(name);
                }
            }
            return Some(KeyBinding {
                call: first,
                exact: false,
                props: Some(props),
            });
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
