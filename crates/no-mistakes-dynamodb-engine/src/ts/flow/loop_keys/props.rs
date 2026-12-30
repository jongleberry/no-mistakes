use super::super::super::literals::{prop_key_name, unwrap_ast};
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, Expression, MemberExpression, ObjectExpression,
    ObjectPropertyKind,
};

impl FlowIndex {
    pub(in crate::ts::flow) fn static_prop_slot(&self, expr: &Expression<'_>) -> Option<KeySlot> {
        let member = match unwrap_ast(expr) {
            Expression::ChainExpression(chain) => chain.expression.as_member_expression()?,
            other => other.as_member_expression()?,
        };
        let prop = member.static_property_name()?.as_str()?;
        let Expression::Identifier(id) = unwrap_ast(member.object()) else {
            return None;
        };
        Some(KeySlot::Prop(self.timers.declaration(id)?, prop.to_owned()))
    }

    pub(super) fn seed_carried_object(&mut self, binding: u32, obj: &ObjectExpression<'_>) {
        if !self.cursor_flow.can_track_prop(binding) {
            return;
        }
        for entry in &obj.properties {
            match entry {
                ObjectPropertyKind::ObjectProperty(prop) => {
                    if let Some(name) = prop_key_name(&prop.key) {
                        let slot = KeySlot::Prop(binding, name);
                        self.cursor_flow.keys.remove(&slot);
                        if let Some(call) = self.exact_carried_key(&prop.value) {
                            self.cursor_flow.keys.insert(slot, call);
                        }
                    } else {
                        self.cursor_flow.clear_var(binding);
                    }
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    if let Some(name) = prop_key_name(&method.key) {
                        self.cursor_flow.keys.remove(&KeySlot::Prop(binding, name));
                    } else {
                        self.cursor_flow.clear_var(binding);
                    }
                }
                ObjectPropertyKind::SpreadProperty(_) => self.cursor_flow.clear_var(binding),
            }
        }
    }

    pub(super) fn seed_carried_response(&mut self, binding: u32, call: usize) {
        if self.cursor_flow.can_track_prop(binding)
            && self.ts_response_field(call, "LastEvaluatedKey").is_some()
        {
            self.cursor_flow
                .keys
                .insert(KeySlot::Prop(binding, "LastEvaluatedKey".to_owned()), call);
        }
    }

    pub(in crate::ts) fn record_carried_member_assign(&mut self, expr: &AssignmentExpression<'_>) {
        if !self.cursor_flow.live {
            return;
        }
        if let AssignmentTarget::StaticMemberExpression(m) = &expr.left {
            if let Expression::Identifier(id) = unwrap_ast(&m.object) {
                if let Some(binding) = self.timers.binding_at(id.span.start) {
                    let key_val = expr
                        .operator
                        .is_assign()
                        .then(|| self.exact_carried_key(&expr.right))
                        .flatten();
                    self.cursor_flow
                        .remove_slot_and_aliases(&KeySlot::Var(binding));
                    let slot = KeySlot::Prop(binding, m.property.name.to_string());
                    self.cursor_flow.keys.remove(&slot);
                    if self.cursor_flow.can_track_prop(binding) {
                        if let Some(call) = key_val {
                            self.cursor_flow.keys.insert(slot, call);
                        }
                    }
                }
                return;
            }
        }
        if let Some(member) = expr.left.as_member_expression() {
            self.clear_member_target(member);
        }
    }

    fn clear_member_target(&mut self, member: &MemberExpression<'_>) {
        let mut cur = unwrap_ast(member.object());
        let mut last_prop = member
            .static_property_name()
            .and_then(|s| s.as_str())
            .map(str::to_owned);
        let mut computed = last_prop.is_none();
        while let Some(inner) = cur.as_member_expression() {
            if let Some(name) = inner.static_property_name().and_then(|s| s.as_str()) {
                last_prop = Some(name.to_owned());
                computed = false;
            } else {
                last_prop = None;
                computed = true;
            }
            cur = unwrap_ast(inner.object());
        }
        if let Expression::Identifier(id) = cur {
            if let Some(binding) = self.timers.binding_at(id.span.start) {
                self.cursor_flow
                    .remove_slot_and_aliases(&KeySlot::Var(binding));
                if computed {
                    self.cursor_flow.clear_var(binding);
                } else if let Some(prop) = last_prop {
                    self.cursor_flow
                        .remove_slot_and_aliases(&KeySlot::Prop(binding, prop));
                }
            }
        }
    }

    pub(in crate::ts) fn clear_carried_member_target(&mut self, expr: &Expression<'_>) {
        if let Some(member) = unwrap_ast(expr).as_member_expression() {
            self.clear_member_target(member);
        }
    }

    pub(in crate::ts) fn clear_carried_member(&mut self, object: &Expression<'_>) {
        let mut cur = unwrap_ast(object);
        while let Some(member) = cur.as_member_expression() {
            cur = unwrap_ast(member.object());
        }
        if let Expression::Identifier(id) = cur {
            if let Some(binding) = self.timers.binding_at(id.span.start) {
                self.cursor_flow
                    .remove_slot_and_aliases(&KeySlot::Var(binding));
                self.cursor_flow.clear_var(binding);
            }
        }
    }

    pub(in crate::ts::flow) fn carried_loop_return_key(
        &self,
        expr: &Expression<'_>,
    ) -> Option<usize> {
        let value = self.cursor_return_value(expr);
        let call = if let Some(slot) = self.static_prop_slot(value) {
            self.cursor_flow.keys.get(&slot).copied()?
        } else if let Expression::Identifier(id) = unwrap_ast(value) {
            let binding = self.timers.declaration(id)?;
            self.cursor_flow.keys.get(&KeySlot::Var(binding)).copied()?
        } else {
            return None;
        };
        (self.calls.get(&call).is_some_and(|c| c.helper_received_key)
            && self.mutations.get(&call).is_some_and(|f| f.owes_key()))
        .then_some(call)
    }
}

pub(super) fn response_call(value: Option<Binding>) -> Option<usize> {
    match value {
        Some(Binding::Call(call)) => Some(call),
        _ => None,
    }
}
