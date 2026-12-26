use super::{super::ScopeVisitor, Origin};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::rc::Rc;

mod call_objects;

type ReceiverFields = FxHashMap<String, Vec<Origin>>;
pub(super) struct AggregateObject {
    fields: ReceiverFields,
    directly_changed: bool,
}
pub(super) type AggregateReceivers = FxHashMap<u32, FxHashMap<String, Rc<AggregateObject>>>;

pub(super) fn is_plain_object(object: &ObjectExpression<'_>) -> bool {
    object.properties.iter().all(|property| {
        matches!(
            property,
            ObjectPropertyKind::ObjectProperty(prop) if !prop.key.is_computed()
        ) || matches!(property, ObjectPropertyKind::SpreadProperty(_))
    })
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn bind_aggregate_receivers(
        &mut self,
        name: &str,
        declared: u32,
        initializer: &Expression<'_>,
    ) {
        let object = match unwrap_ts_wrappers(initializer) {
            Expression::ObjectExpression(object) => {
                let mut fields = ReceiverFields::default();
                let mut spread_origins = Vec::new();
                let mut directly_changed = self
                    .inventory_helpers
                    .object_changes
                    .directly_changed(declared);
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::ObjectProperty(property) => {
                            if let Some(key) = static_property_key_name(&property.key) {
                                let origins = self.receiver_origins(&property.value);
                                if origins.is_empty() {
                                    fields.remove(key.as_ref());
                                } else {
                                    fields.insert(key.to_string(), origins);
                                }
                            }
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            let arg =
                                crate::embedded::walk::inventory_helpers::unwrap_empty_object_fallback(
                                    &spread.argument,
                                );
                            if let Expression::Identifier(binding) = arg {
                                if let Some(inner) =
                                    self.aggregate_object(binding.name.as_str()).cloned()
                                {
                                    directly_changed |= inner.directly_changed;
                                    for (key, origins) in &inner.fields {
                                        if key.is_empty() {
                                            for origin in origins {
                                                if !spread_origins.contains(origin) {
                                                    spread_origins.push(origin.clone());
                                                }
                                            }
                                        } else {
                                            fields.insert(key.clone(), origins.clone());
                                        }
                                    }
                                    continue;
                                }
                            }
                            for origin in self.receiver_origins(&spread.argument) {
                                if !spread_origins.contains(&origin) {
                                    spread_origins.push(origin);
                                }
                            }
                        }
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
                if !spread_origins.is_empty() {
                    fields.insert(String::new(), spread_origins);
                }
                (!fields.is_empty()).then(|| {
                    Rc::new(AggregateObject {
                        fields,
                        directly_changed,
                    })
                })
            }
            Expression::Identifier(binding) => {
                self.aggregate_object(binding.name.as_str()).cloned()
            }
            _ => None,
        };
        if let Some((scope, object)) = self.capture_scope(name).zip(object) {
            self.member_query_proof
                .aggregate_receivers
                .entry(scope)
                .or_default()
                .insert(name.to_string(), object);
        }
    }

    pub(super) fn aggregate_member_origins(&self, receiver: &Expression<'_>) -> &[Origin] {
        let Some(member) = unwrap_ts_wrappers(receiver).as_member_expression() else {
            return &[];
        };
        let Expression::Identifier(binding) = unwrap_ts_wrappers(member.object()) else {
            return &[];
        };
        let Some(object) = self.aggregate_object(binding.name.as_str()) else {
            return &[];
        };
        member
            .static_property_name()
            .and_then(|name| object.fields.get(name.as_str()?))
            .or_else(|| object.fields.get(""))
            .map_or(&[], Vec::as_slice)
    }

    pub(in crate::embedded::walk) fn aggregate_all_origins(
        &self,
        receiver: &Expression<'_>,
    ) -> Vec<Origin> {
        let Expression::Identifier(binding) = unwrap_ts_wrappers(receiver) else {
            return Vec::new();
        };
        let Some(object) = self.aggregate_object(binding.name.as_str()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for origins in object.fields.values() {
            for origin in origins {
                if !out.contains(origin) {
                    out.push(origin.clone());
                }
            }
        }
        out
    }

    fn aggregate_object(&self, name: &str) -> Option<&Rc<AggregateObject>> {
        self.member_query_proof
            .aggregate_receivers
            .get(&self.capture_scope(name)?)?
            .get(name)
    }

    pub(super) fn is_opened_transaction_origin(&self, origin: &Origin, offset: u32) -> bool {
        let Origin::Binding(scope_id, name) = origin else {
            return false;
        };
        if *scope_id == 0 || self.capture_scope(name.as_str()) != Some(*scope_id) {
            return false;
        }
        self.scoped
            .transactions
            .get(name.as_str())
            .is_some_and(|spans| {
                spans.iter().any(|span| {
                    span.start <= offset
                        && offset < span.end
                        && (self.scoped.transaction_callbacks.contains(&span.start)
                            || !self.scoped.transaction_parameters.contains(&span.start))
                })
            })
    }

    pub(super) fn all_opened_transaction_origins(
        &self,
        expr: &Expression<'_>,
        offset: u32,
    ) -> bool {
        let arg = crate::embedded::walk::inventory_helpers::unwrap_empty_object_fallback(expr);
        let Expression::Identifier(binding) = arg else {
            return false;
        };
        if self
            .aggregate_object(binding.name.as_str())
            .is_none_or(|object| object.directly_changed)
        {
            return false;
        }
        let origins = self.aggregate_all_origins(arg);
        !origins.is_empty()
            && origins
                .iter()
                .all(|origin| self.is_opened_transaction_origin(origin, offset))
    }
}
