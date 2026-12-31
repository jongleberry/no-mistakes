use super::super::super::literals::unwrap_ast;
use super::replay::BackEdgeReplay;
use super::replay_args::Entries;
use super::replay_state::KeyBinding;
use crate::flow_index::cursor_loop::KeySlot;
use oxc_ast::ast::{AssignmentExpression, Expression, IdentifierReference, ObjectExpression};

impl BackEdgeReplay<'_> {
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

    pub(super) fn install_object_key(
        &mut self,
        binding: u32,
        var_key: Option<KeyBinding>,
        props: Vec<(String, usize)>,
    ) {
        self.state.keys.retain(|slot, _| slot.binding() != binding);
        if self.flow.cursor_flow.can_track_prop(binding) {
            for (prop, call) in props {
                self.state
                    .keys
                    .insert(KeySlot::Prop(binding, prop), KeyBinding::exact(call));
            }
        }
        if let Some(entry) = var_key.filter(|_| self.flow.cursor_flow.can_track(binding)) {
            self.state.keys.insert(KeySlot::Var(binding), entry);
        }
    }

    pub(super) fn replay_ident_assign(
        &mut self,
        id: &IdentifierReference<'_>,
        expr: &AssignmentExpression<'_>,
    ) {
        if expr.operator.is_assign() {
            if let Expression::ObjectExpression(obj) = unwrap_ast(&expr.right) {
                let (var_key, props) = self.eval_object_key(obj);
                if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                    self.install_object_key(binding, var_key, props);
                }
                return;
            }
        }
        let val = self.eval_single_key(&expr.right);
        let Some(binding) = self.flow.timers.binding_at(id.span.start) else {
            return;
        };
        self.state.keys.retain(|slot, _| slot.binding() != binding);
        if let Some(entry) = val.filter(|_| expr.operator.is_assign()) {
            if self.flow.cursor_flow.can_track(binding) {
                self.state.keys.insert(KeySlot::Var(binding), entry);
            }
        } else if expr.operator.is_assign() {
            self.replay_bind_item_init(binding, &expr.right);
        }
    }
}
