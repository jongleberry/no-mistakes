use super::{super::ScopeVisitor, Origin};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectPropertyKind, PropertyKind};
use std::rc::Rc;

type ReceiverFields = FxHashMap<String, Vec<Origin>>;
pub(super) type AggregateReceivers = FxHashMap<u32, FxHashMap<String, Rc<ReceiverFields>>>;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn bind_aggregate_receivers(
        &mut self,
        name: &str,
        initializer: &Expression<'_>,
    ) {
        let fields = match unwrap_ts_wrappers(initializer) {
            Expression::ObjectExpression(object) => {
                let fields = object
                    .properties
                    .iter()
                    .filter_map(|property| {
                        let ObjectPropertyKind::ObjectProperty(property) = property else {
                            return None;
                        };
                        if property.kind != PropertyKind::Init {
                            return None;
                        }
                        let key = static_property_key_name(&property.key)?;
                        let origins = self.receiver_origins(&property.value);
                        (!origins.is_empty()).then(|| (key.to_string(), origins))
                    })
                    .collect::<ReceiverFields>();
                (!fields.is_empty()).then(|| Rc::new(fields))
            }
            Expression::Identifier(binding) => {
                self.aggregate_fields(binding.name.as_str()).cloned()
            }
            _ => None,
        };
        if let Some((scope, fields)) = self.capture_scope(name).zip(fields) {
            self.member_query_proof
                .aggregate_receivers
                .entry(scope)
                .or_default()
                .insert(name.to_string(), fields);
        }
    }

    pub(super) fn aggregate_member_origins(&self, receiver: &Expression<'_>) -> &[Origin] {
        let Some(member) = unwrap_ts_wrappers(receiver).as_member_expression() else {
            return &[];
        };
        let Expression::Identifier(binding) = unwrap_ts_wrappers(member.object()) else {
            return &[];
        };
        member
            .static_property_name()
            .and_then(|name| {
                self.aggregate_fields(binding.name.as_str())?
                    .get(name.as_str()?)
            })
            .map_or(&[], Vec::as_slice)
    }

    fn aggregate_fields(&self, name: &str) -> Option<&Rc<ReceiverFields>> {
        self.member_query_proof
            .aggregate_receivers
            .get(&self.capture_scope(name)?)?
            .get(name)
    }

    pub(in crate::embedded::walk) fn revoke_aggregate_values(
        &mut self,
        expression: &Expression<'_>,
    ) {
        match expression {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let value = match property {
                        ObjectPropertyKind::ObjectProperty(value) => &value.value,
                        ObjectPropertyKind::SpreadProperty(value) => &value.argument,
                    };
                    self.revoke_query_receiver(value);
                }
            }
            Expression::ArrayExpression(array) => {
                for value in &array.elements {
                    if let Some(value) = value.as_expression() {
                        self.revoke_query_receiver(value);
                    }
                }
            }
            _ => {}
        }
    }
}
