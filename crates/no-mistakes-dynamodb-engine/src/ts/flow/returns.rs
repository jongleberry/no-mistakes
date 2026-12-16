use super::super::{
    control_flow::name,
    literals::{prop_key_name, unwrap_ast},
};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, ReturnStatement};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

struct ReturnProperty {
    binding: Binding,
    may_be_overwritten: bool,
}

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
            if let Some(binding) = self.return_binding(value) {
                self.record_returned_binding(binding, false);
            }
            return;
        };
        let mut properties = FxHashMap::default();
        self.capture_return_properties(object, &mut properties);
        // Each property keeps the binding it captured, but later properties
        // may have mutated the object behind that binding.
        for property in properties.into_values() {
            self.record_returned_binding(property.binding, property.may_be_overwritten);
        }
    }

    fn capture_return_properties<'a>(
        &mut self,
        object: &ObjectExpression<'a>,
        properties: &mut FxHashMap<String, ReturnProperty>,
    ) {
        for entry in &object.properties {
            if let ObjectPropertyKind::SpreadProperty(spread) = entry {
                if let Expression::ObjectExpression(source) = unwrap_ast(&spread.argument) {
                    self.capture_return_properties(source, properties);
                    continue;
                }
            }
            self.visit_object_property_kind(entry);
            match entry {
                ObjectPropertyKind::ObjectProperty(prop) => {
                    if let Some(key) = prop_key_name(&prop.key) {
                        if key != "__proto__" || prop.shorthand || prop.key.is_computed() {
                            if let Some(binding) = self.return_binding(&prop.value) {
                                properties.insert(
                                    key,
                                    ReturnProperty {
                                        binding,
                                        may_be_overwritten: false,
                                    },
                                );
                            } else {
                                properties.remove(&key);
                            }
                        }
                        continue;
                    }
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    if let Some(key) = prop_key_name(&method.key) {
                        properties.remove(&key);
                        continue;
                    }
                }
                _ => {}
            }
            // An unknown key may overwrite a capture. Keep its name so
            // a later known property can still prove the overwrite.
            for property in properties.values_mut() {
                property.may_be_overwritten = true;
            }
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

    fn record_returned_binding(&mut self, binding: Binding, may_be_overwritten: bool) {
        match binding {
            Binding::Call(key) if !may_be_overwritten => {
                let response = self.calls.entry(key).or_default();
                response.returned = true;
                if let Some(state) = self.mutations.get(&key) {
                    response.loss.unread |= state.removed;
                    response.loss.stripped |= state.stripped;
                    response.ambiguous_items |=
                        state.possible_cursor_strip && state.read & CURSOR == 0;
                }
            }
            Binding::SavedItems(key) if self.saved_items_lack_cursor(key) => {
                let response = self.calls.entry(key).or_default();
                if may_be_overwritten {
                    response.ambiguous_items = true;
                } else {
                    response.loss.unread |= CURSOR;
                }
            }
            _ => {}
        }
    }

    fn saved_items_lack_cursor(&self, key: usize) -> bool {
        self.mutations.get(&key).is_some_and(|state| {
            state.possible_cursor_strip && state.read & CURSOR == 0 && !state.attempted_cursor_read
        })
    }
}
