use super::super::{
    control_flow::name,
    literals::{prop_key_name, unwrap_ast},
};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, ReturnStatement};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

struct ReturnProperty {
    bindings: Vec<Binding>,
    uncertain: bool,
}

impl FlowIndex {
    pub(super) fn tracks_expression_paths(&self) -> bool {
        self.current.is_some()
            || self.scopes[self.function_base..].iter().any(|scope| {
                scope
                    .values()
                    .any(|binding| binding.is_some_and(Binding::is_response))
            })
    }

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
            let property = self.visit_return_property_value(value);
            self.record_returned_property(property, false);
            return;
        };
        let mut properties = FxHashMap::default();
        let opaque_keys = self.capture_return_properties(object, &mut properties);
        // Each property keeps the binding it captured, but later properties
        // may have mutated the object behind that binding.
        for property in properties.into_values() {
            self.record_returned_property(property, opaque_keys);
        }
    }

    fn capture_return_properties<'a>(
        &mut self,
        object: &ObjectExpression<'a>,
        properties: &mut FxHashMap<String, ReturnProperty>,
    ) -> bool {
        let mut opaque_keys = false;
        for entry in &object.properties {
            if let ObjectPropertyKind::SpreadProperty(spread) = entry {
                if let Expression::ObjectExpression(source) = unwrap_ast(&spread.argument) {
                    opaque_keys |= self.capture_return_properties(source, properties);
                    continue;
                }
            }
            match entry {
                ObjectPropertyKind::ObjectProperty(prop) => {
                    self.visit_property_key(&prop.key);
                    let property = self.visit_return_property_value(&prop.value);
                    if let Some(key) = prop_key_name(&prop.key) {
                        if key != "__proto__" || prop.shorthand || prop.key.is_computed() {
                            properties.insert(key, property);
                        }
                        continue;
                    }
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    self.visit_object_property_kind(entry);
                    if let Some(key) = prop_key_name(&method.key) {
                        properties.remove(&key);
                        continue;
                    }
                }
                ObjectPropertyKind::SpreadProperty(_) => self.visit_object_property_kind(entry),
            }
            // An unknown key may overwrite a capture. Keep its name so
            // a later known property can still prove the overwrite.
            opaque_keys = true;
            for property in properties.values_mut() {
                property.uncertain = true;
            }
        }
        opaque_keys
    }

    fn visit_return_property_value(&mut self, value: &Expression<'_>) -> ReturnProperty {
        if matches!(
            unwrap_ast(value),
            Expression::LogicalExpression(_) | Expression::ConditionalExpression(_)
        ) && self.tracks_expression_paths()
        {
            let outcomes = self.expression_value(value, true);
            return ReturnProperty {
                bindings: self.finish_expression(outcomes),
                uncertain: true,
            };
        }
        self.visit_expression(value);
        ReturnProperty {
            bindings: self.return_binding(value).into_iter().collect(),
            uncertain: false,
        }
    }

    fn record_returned_property(&mut self, property: ReturnProperty, opaque_keys: bool) {
        for binding in property.bindings {
            self.record_returned_binding(binding, property.uncertain, opaque_keys);
        }
    }

    pub(super) fn return_binding(&self, value: &Expression<'_>) -> Option<Binding> {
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

    fn record_returned_binding(&mut self, binding: Binding, uncertain: bool, opaque_keys: bool) {
        match binding {
            Binding::Call(key) if !uncertain => {
                let response = self.calls.entry(key).or_default();
                response.returned = true;
                if let Some(state) = self.mutations.get(&key) {
                    response.loss.unread |= state.removed;
                    response.loss.stripped |= state.stripped;
                    response.ambiguous_items |=
                        state.possible_cursor_strip && state.read & CURSOR == 0;
                }
            }
            Binding::SavedItems(key) => {
                let Some(state) = self.mutations.get(&key) else {
                    return;
                };
                if state.read & CURSOR != 0 || state.attempted_cursor_read {
                    return;
                }
                let response = self.calls.entry(key).or_default();
                if opaque_keys || uncertain {
                    // Unknown return keys may themselves carry the cursor.
                    response.ambiguous_items |= opaque_keys || state.possible_cursor_strip;
                } else {
                    response.definite_items_return = true;
                    if state.possible_cursor_strip {
                        response.loss.unread |= CURSOR;
                    }
                }
            }
            _ => {}
        }
    }
}
