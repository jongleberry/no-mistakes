//! Copy on write with the existing SQL path snapshots. Builder effects follow
//! object identities across aliases, while assignment replaces just one slot.
use super::{ScopeVisitor, Value};
use crate::fx::FxHashMap;
use std::sync::Arc;

#[derive(Clone, Hash, PartialEq, Eq)]
pub(in crate::embedded::walk) enum Slot {
    Local(u32, String),
    Builder(u32),
}

pub(in crate::embedded::walk) type Bindings = Arc<FxHashMap<Slot, Value>>;

impl Value {
    pub(super) fn combine(&mut self, other: &Self) {
        self.helpers.extend(other.helpers.iter().cloned());
        self.writers.extend(other.writers.iter().cloned());
        self.origins.extend(&other.origins);
        self.unresolved = true;
        self.text = None;
        self.ambiguous = true;
    }
}

fn join(left: &Bindings, right: &Bindings) -> Bindings {
    if Arc::ptr_eq(left, right) {
        return left.clone();
    }
    let mut result = left.as_ref().clone();
    for (key, value) in &mut result {
        match right.get(key) {
            Some(other) if other == value => {}
            Some(other) => value.combine(other),
            None => value.combine(&Value::default()),
        }
    }
    for (key, value) in right.iter() {
        if !left.contains_key(key) {
            let mut merged = Value::default();
            merged.combine(value);
            result.insert(key.clone(), merged);
        }
    }
    Arc::new(result)
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn begin_output_try(&mut self) {
        if let Some(state) = &mut self.outputs {
            state
                .caught
                .push((state.frames.len(), state.bindings.clone()));
        }
    }

    pub(super) fn note_output_throw(&mut self) {
        let Some(state) = &mut self.outputs else {
            return;
        };
        // Deferred function bodies cannot throw into the enclosing try.
        if let Some((depth, caught)) = state.caught.last_mut() {
            if state.frames[*depth..]
                .iter()
                .all(|(saved, _)| saved.is_none())
            {
                *caught = join(caught, &state.bindings);
            }
        }
    }

    pub(in crate::embedded::walk) fn enter_output_catch(&mut self) {
        if let Some(state) = &mut self.outputs {
            let (_, caught) = state.caught.pop().expect("matching try");
            state.bindings = join(&caught, &state.bindings);
        }
    }

    pub(in crate::embedded::walk) fn output_snapshot(&self) -> Option<Bindings> {
        self.outputs.as_ref().map(|state| state.bindings.clone())
    }

    pub(in crate::embedded::walk) fn restore_outputs(&mut self, snapshot: &Option<Bindings>) {
        if let (Some(state), Some(values)) = (&mut self.outputs, snapshot) {
            state.bindings = values.clone();
        }
    }

    pub(in crate::embedded::walk) fn join_outputs(
        &mut self,
        left: &Option<Bindings>,
        right: &Option<Bindings>,
    ) {
        if let (Some(state), Some(left), Some(right)) = (&mut self.outputs, left, right) {
            state.bindings = join(left, right);
        }
    }

    pub(in crate::embedded::walk) fn enter_outputs(&mut self, start: u32, immediate: bool) {
        if let Some(state) = &mut self.outputs {
            let callback = state.callbacks.remove(&start);
            state
                .frames
                .push(((!immediate).then(|| state.bindings.clone()), callback));
        }
    }

    pub(in crate::embedded::walk) fn leave_outputs(&mut self) {
        if let Some(state) = &mut self.outputs {
            if let Some((Some(before), callback)) = state.frames.pop() {
                state.bindings = if callback {
                    join(&before, &state.bindings)
                } else {
                    before
                };
            }
        }
    }

    pub(super) fn store_output(&mut self, name: &str, value: Option<Value>) {
        let Some(scope) = self.capture_scope(name) else {
            return;
        };
        let state = self.outputs.as_mut().expect("requested outputs");
        let key = Slot::Local(scope, name.to_owned());
        if let Some(value) = value {
            Arc::make_mut(&mut state.bindings).insert(key, value);
        } else if state.bindings.contains_key(&key) {
            Arc::make_mut(&mut state.bindings).remove(&key);
        }
    }

    pub(super) fn output_binding(&self, name: &str) -> Option<Value> {
        let bindings = &self.outputs.as_ref()?.bindings;
        let mut value = bindings
            .get(&Slot::Local(self.capture_scope(name)?, name.to_owned()))?
            .clone();
        let reader = (self.capture_scope(name)?, name.to_owned());
        self.apply_effects(&mut value, Some(&reader));
        let binding = self.binding(name)?;
        if !value.ambiguous && value.text.is_some() {
            if let Some(sql) = &binding.sql {
                value.text = Some(sql.clone());
            }
        }
        value.unresolved |= binding.kind == crate::EmbeddedSqlKind::Dynamic;
        Some(value)
    }

    pub(super) fn apply_effects(&self, value: &mut Value, reader: Option<&(u32, String)>) {
        let state = self.outputs.as_ref().expect("requested outputs");
        for origin in &value.origins {
            if let Some(effect) = state.bindings.get(&Slot::Builder(*origin)) {
                value.unresolved |= effect.writers.iter().any(|writer| Some(writer) != reader);
                value.helpers.extend(effect.helpers.iter().cloned());
                value.unresolved |= effect.unresolved || effect.ambiguous;
            }
        }
    }

    pub(in crate::embedded::walk) fn output_link(
        &mut self,
        name: &str,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) {
        let Some(value) = self.output_binding(name) else {
            return;
        };
        let mut part = Value::default();
        self.append_output(&mut part, call, 32);
        let writer = (
            self.capture_scope(name).expect("bound output"),
            name.to_owned(),
        );
        let state = self.outputs.as_mut().expect("requested outputs");
        for origin in value.origins {
            let effect = Arc::make_mut(&mut state.bindings)
                .entry(Slot::Builder(origin))
                .or_default();
            effect.writers.insert(writer.clone());
            effect.helpers.extend(part.helpers.iter().cloned());
            effect.unresolved |= part.unresolved || value.ambiguous;
        }
    }
}
