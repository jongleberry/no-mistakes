use super::super::super::literals::unwrap_ast;
use super::props;
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, VariableDeclarator,
};

struct CarriedRhs {
    keys: Vec<usize>,
    find: Vec<usize>,
    matched: Vec<usize>,
    pending: Vec<usize>,
}

impl CarriedRhs {
    fn from_expr(flow: &FlowIndex, expr: Option<&Expression<'_>>) -> Self {
        Self {
            keys: expr.map(|e| flow.exact_carried_keys(e)).unwrap_or_default(),
            find: expr.map(|e| flow.find_item_calls(e)).unwrap_or_default(),
            matched: expr
                .map(|e| flow.item_slot_calls(e, false))
                .unwrap_or_default(),
            pending: expr
                .map(|e| flow.item_slot_calls(e, true))
                .unwrap_or_default(),
        }
    }

    fn has_item(&self) -> bool {
        !self.find.is_empty() || !self.matched.is_empty() || !self.pending.is_empty()
    }
}

impl FlowIndex {
    pub(in crate::ts) fn record_carried_decl(&mut self, decl: &VariableDeclarator<'_>) {
        if !self.cursor_flow.live {
            return;
        }
        let init = decl.init.as_ref();
        let rhs = CarriedRhs::from_expr(self, init);
        for id in decl.id.get_binding_identifiers() {
            self.cursor_flow
                .clear_var(self.timers.binding_id(id.span.start));
        }
        match &decl.id {
            BindingPattern::BindingIdentifier(id) => {
                let binding = self.timers.binding_id(id.span.start);
                let resp = props::response_call(self.binding(id.name.as_str()));
                self.bind_carried_value(binding, init, resp, rhs);
            }
            BindingPattern::ObjectPattern(pattern) => {
                if !rhs.matched.is_empty() {
                    for id in decl.id.get_binding_identifiers() {
                        let b = self.timers.binding_id(id.span.start);
                        if self.cursor_flow.can_track(b) {
                            self.cursor_flow
                                .keys
                                .insert(KeySlot::MatchedItem(b), rhs.matched.clone());
                        }
                    }
                    return;
                }
                let Some(Expression::Identifier(src)) = init.map(unwrap_ast) else {
                    return;
                };
                let Some(Binding::Call(call)) = self.binding(src.name.as_str()) else {
                    return;
                };
                if self.ts_response_field(call, "LastEvaluatedKey").is_none() {
                    return;
                }
                for prop in &pattern.properties {
                    if crate::ts::literals::prop_key_name(&prop.key).as_deref()
                        == Some("LastEvaluatedKey")
                    {
                        if let BindingPattern::BindingIdentifier(id) = &prop.value {
                            let binding = self.timers.binding_id(id.span.start);
                            if self.cursor_flow.can_track(binding) {
                                self.cursor_flow.insert_key(KeySlot::Var(binding), call);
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
        if !expr.operator.is_assign() {
            self.cursor_flow.clear_var(binding);
            return;
        }
        let rhs = CarriedRhs::from_expr(self, Some(&expr.right));
        self.cursor_flow.clear_var(binding);
        self.bind_carried_value(binding, Some(&expr.right), props::response_call(value), rhs);
    }

    fn bind_carried_value(
        &mut self,
        binding: u32,
        init: Option<&Expression<'_>>,
        resp: Option<usize>,
        rhs: CarriedRhs,
    ) {
        if !rhs.keys.is_empty() && self.cursor_flow.can_track(binding) {
            self.cursor_flow
                .keys
                .insert(KeySlot::Var(binding), rhs.keys);
        } else if rhs.has_item() {
            if !self.cursor_flow.can_track(binding) {
                return;
            }
            if !rhs.find.is_empty() {
                self.cursor_flow
                    .keys
                    .insert(KeySlot::PendingItem(binding), rhs.find);
            } else if !rhs.matched.is_empty() {
                self.cursor_flow
                    .keys
                    .insert(KeySlot::MatchedItem(binding), rhs.matched);
            } else {
                self.cursor_flow
                    .keys
                    .insert(KeySlot::PendingItem(binding), rhs.pending);
            }
        } else if let Some(call) = resp {
            self.seed_carried_response(binding, call);
        } else if let Some(Expression::ObjectExpression(obj)) = init.map(unwrap_ast) {
            self.seed_carried_object(binding, obj);
        }
    }
}
