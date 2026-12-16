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
    computed_cursor: Option<(usize, bool)>,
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
            let property = self.visit_return_property_value(value);
            self.record_returned_property(property, false);
            return;
        };
        let mut properties = FxHashMap::default();
        let may_supply_cursor = self.capture_return_properties(object, &mut properties);
        // Each property keeps the binding it captured, but later properties
        // may have mutated the object behind that binding.
        for property in properties.into_values() {
            self.record_returned_property(property, may_supply_cursor);
        }
    }

    fn capture_return_properties<'a>(
        &mut self,
        object: &ObjectExpression<'a>,
        properties: &mut FxHashMap<String, ReturnProperty>,
    ) -> bool {
        let mut may_supply_cursor = false;
        for entry in &object.properties {
            if let ObjectPropertyKind::SpreadProperty(spread) = entry {
                if let Expression::ObjectExpression(source) = unwrap_ast(&spread.argument) {
                    may_supply_cursor |= self.capture_return_properties(source, properties);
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
                    may_supply_cursor |= !self.absence_literal(&prop.value)
                        && !matches!(
                            unwrap_ast(&prop.value),
                            Expression::BooleanLiteral(_)
                                | Expression::NumericLiteral(_)
                                | Expression::StringLiteral(_)
                                | Expression::BigIntLiteral(_)
                        );
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    self.visit_object_property_kind(entry);
                    if let Some(key) = prop_key_name(&method.key) {
                        properties.remove(&key);
                        continue;
                    }
                    may_supply_cursor = true;
                }
                ObjectPropertyKind::SpreadProperty(_) => {
                    self.visit_object_property_kind(entry);
                    may_supply_cursor = true;
                }
            }
            // An unknown key may overwrite a capture. Keep its name so
            // a later known property can still prove the overwrite.
            for property in properties.values_mut() {
                property.uncertain = true;
            }
        }
        may_supply_cursor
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
                computed_cursor: None,
                uncertain: true,
            };
        }
        self.visit_expression(value);
        ReturnProperty {
            bindings: self.return_binding(value).into_iter().collect(),
            computed_cursor: self.computed_return_cursor(value),
            uncertain: false,
        }
    }

    fn record_returned_property(&mut self, property: ReturnProperty, may_supply_cursor: bool) {
        if let Some((call, possibly_stripped)) = property.computed_cursor {
            let response = self.calls.entry(call).or_default();
            if possibly_stripped || property.uncertain {
                response.ambiguous_items |= response.items;
            } else {
                response.token = true;
            }
        }
        for binding in property.bindings {
            self.record_returned_binding(binding, property.uncertain, may_supply_cursor);
        }
    }

    fn computed_return_cursor(&self, value: &Expression<'_>) -> Option<(usize, bool)> {
        let Expression::ComputedMemberExpression(member) = unwrap_ast(value) else {
            return None;
        };
        if member.static_property_name()? != "LastEvaluatedKey" {
            return None;
        }
        let Binding::Call(call) = self.binding(&name(&member.object)?)? else {
            return None;
        };
        let state = self.mutations.get(&call).copied().unwrap_or_default();
        (state.stripped & CURSOR == 0).then_some((call, state.possible_cursor_strip))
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

    fn record_returned_binding(
        &mut self,
        binding: Binding,
        uncertain: bool,
        may_supply_cursor: bool,
    ) {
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
                if may_supply_cursor || uncertain {
                    // Unknown return keys may themselves carry the cursor.
                    response.ambiguous_items |= may_supply_cursor || state.possible_cursor_strip;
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
