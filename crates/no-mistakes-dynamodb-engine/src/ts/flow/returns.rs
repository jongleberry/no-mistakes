use super::super::{
    control_flow::name,
    literals::{prop_key_name, unwrap_ast},
};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, ObjectPropertyKind, ReturnStatement};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

impl FlowIndex {
    pub(super) fn visit_flow_return<'a>(&mut self, stmt: &ReturnStatement<'a>) {
        self.record_batch_return(stmt);
        if let Some(value) = &stmt.argument {
            if !self.forwards_selected_cursor(value) {
                self.visit_return_value(value);
            }
        }
        if let Some(paths) = self.batch_paths() {
            paths.break_to(None);
        }
    }

    fn visit_return_value<'a>(&mut self, value: &Expression<'a>) {
        let Expression::ObjectExpression(object) = unwrap_ast(value) else {
            self.visit_expression(value);
            self.record_returned_binding(self.return_binding(value));
            return;
        };
        let mut properties = FxHashMap::default();
        for entry in &object.properties {
            self.visit_object_property_kind(entry);
            let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                properties.clear();
                continue;
            };
            if let Some(key) = prop_key_name(&prop.key) {
                properties.insert(key, self.return_binding(&prop.value));
            } else {
                properties.clear();
            }
        }
        // Each property keeps the binding it captured, but later properties
        // may have mutated the object behind that binding.
        for binding in properties.into_values() {
            self.record_returned_binding(binding);
        }
    }

    fn return_binding(&self, value: &Expression<'_>) -> Option<Binding> {
        match unwrap_ast(value) {
            Expression::StaticMemberExpression(member) if member.property.name == "Items" => {
                self.field(&name(&member.object)?, "Items")
            }
            Expression::AssignmentExpression(assignment) if assignment.operator.is_assign() => {
                self.binding(assignment.left.get_identifier_name()?)
            }
            _ => self.binding(&name(value)?),
        }
    }

    fn record_returned_binding(&mut self, binding: Option<Binding>) {
        match binding {
            Some(Binding::Call(key)) => {
                let response = self.calls.entry(key).or_default();
                response.returned = true;
                if let Some(state) = self.mutations.get(&key) {
                    response.loss.unread |= state.removed;
                    response.loss.stripped |= state.stripped;
                    response.ambiguous_items |=
                        state.possible_cursor_strip && state.read & CURSOR == 0;
                }
            }
            Some(Binding::SavedItems(key))
                if self.mutations.get(&key).is_some_and(|state| {
                    state.possible_cursor_strip
                        && state.read & CURSOR == 0
                        && !state.attempted_cursor_read
                }) =>
            {
                self.calls.entry(key).or_default().loss.unread |= CURSOR;
            }
            _ => {}
        }
    }
}
