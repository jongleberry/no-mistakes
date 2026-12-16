use super::super::{
    control_flow::name,
    literals::{prop_key_name, unwrap_ast},
};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, ReturnStatement};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;
use rustc_hash::FxHashMap;

struct ReturnProperty {
    bindings: Vec<Binding>,
    uncertain: bool,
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
            self.record_returned_property(self.returned_property(value));
            return;
        };
        let mut properties = FxHashMap::default();
        self.capture_return_properties(object, &mut properties);
        // Each property keeps the binding it captured, but later properties
        // may have mutated the object behind that binding.
        for property in properties.into_values() {
            self.record_returned_property(property);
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
                            properties.insert(key, self.returned_property(&prop.value));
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
                property.uncertain = true;
            }
        }
    }

    fn returned_property(&self, value: &Expression<'_>) -> ReturnProperty {
        if let Some(binding) = self.return_binding(value) {
            return ReturnProperty {
                bindings: vec![binding],
                uncertain: false,
            };
        }
        let mut bindings = Vec::new();
        self.collect_possible_items(value, &mut bindings);
        ReturnProperty {
            bindings,
            uncertain: true,
        }
    }

    fn collect_possible_items(&self, value: &Expression<'_>, bindings: &mut Vec<Binding>) {
        match unwrap_ast(value) {
            Expression::LogicalExpression(expr) => {
                // A DynamoDB Items array is truthy. The left operand of &&
                // cannot return that array, since a truthy value evaluates the right.
                if expr.operator != LogicalOperator::And {
                    self.collect_possible_items(&expr.left, bindings);
                }
                self.collect_possible_items(&expr.right, bindings);
            }
            Expression::ConditionalExpression(expr) => {
                self.collect_possible_items(&expr.consequent, bindings);
                self.collect_possible_items(&expr.alternate, bindings);
            }
            _ => {
                if let Some(binding @ Binding::SavedItems(_)) = self.return_binding(value) {
                    bindings.push(binding);
                }
            }
        }
    }

    fn record_returned_property(&mut self, property: ReturnProperty) {
        for binding in property.bindings {
            self.record_returned_binding(binding, property.uncertain);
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

    fn record_returned_binding(&mut self, binding: Binding, uncertain: bool) {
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
            Binding::SavedItems(key) if self.saved_items_lack_cursor(key) => {
                let response = self.calls.entry(key).or_default();
                if uncertain {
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
