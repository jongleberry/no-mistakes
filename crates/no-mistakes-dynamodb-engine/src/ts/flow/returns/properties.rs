//! The properties of a returned value and the keys each one carries.

use super::super::super::literals::{prop_key_name, unwrap_ast};
use super::ReturnProperty;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

impl FlowIndex {
    pub(super) fn capture_return_properties(
        &mut self,
        object: &ObjectExpression<'_>,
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
            let mut spread_keys = None;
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
                ObjectPropertyKind::SpreadProperty(spread) => {
                    // `...(key && { next })` adds the key whenever there is one.
                    let cursors = self.carried(&spread.argument);
                    spread_keys = Some((format!("...{}", spread.span.start), cursors));
                    self.visit_object_property_kind(entry);
                    may_supply_cursor = true;
                }
            }
            // An unknown key may overwrite a capture. Keep its name so
            // a later known property can still prove the overwrite.
            for property in properties.values_mut() {
                property.uncertain = true;
            }
            if let Some((name, cursors)) = spread_keys {
                let property = ReturnProperty {
                    bindings: Vec::new(),
                    uncertain: false,
                    cursors,
                };
                properties.insert(name, property);
            }
        }
        may_supply_cursor
    }

    pub(super) fn visit_return_property_value(&mut self, value: &Expression<'_>) -> ReturnProperty {
        let cursors = self.carried(value);
        if cursors.is_empty()
            && matches!(
                unwrap_ast(value),
                Expression::LogicalExpression(_) | Expression::ConditionalExpression(_)
            )
            && self.tracks_expression_paths()
        {
            let outcomes = self.expression_value(value, true);
            return ReturnProperty {
                bindings: self.finish_expression(outcomes),
                cursors,
                uncertain: true,
            };
        }
        self.visit_expression(value);
        ReturnProperty {
            bindings: self.return_binding(value).into_iter().collect(),
            cursors,
            uncertain: false,
        }
    }
}
