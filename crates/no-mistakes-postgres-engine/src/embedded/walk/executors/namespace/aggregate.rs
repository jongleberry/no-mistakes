use super::{super::ScopeVisitor, Origin};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::rc::Rc;

mod call_objects;

type ReceiverFields = FxHashMap<String, Vec<Origin>>;
pub(super) type AggregateReceivers = FxHashMap<u32, FxHashMap<String, Rc<ReceiverFields>>>;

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
        initializer: &Expression<'_>,
    ) {
        let fields = match unwrap_ts_wrappers(initializer) {
            Expression::ObjectExpression(object) => {
                let mut fields = ReceiverFields::default();
                let mut spread_origins = Vec::new();
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::ObjectProperty(property) => {
                            if let Some(key) = static_property_key_name(&property.key) {
                                let origins = self.receiver_origins(&property.value);
                                if !origins.is_empty() {
                                    fields.insert(key.to_string(), origins);
                                }
                            }
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            for origin in self
                                .receiver_origins(&spread.argument)
                                .into_iter()
                                .chain(self.aggregate_all_origins(&spread.argument))
                            {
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

    pub(in crate::embedded::walk) fn aggregate_all_origins(
        &self,
        receiver: &Expression<'_>,
    ) -> Vec<Origin> {
        let Expression::Identifier(binding) = unwrap_ts_wrappers(receiver) else {
            return Vec::new();
        };
        let Some(fields) = self.aggregate_fields(binding.name.as_str()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for origins in fields.values() {
            for origin in origins {
                if !out.contains(origin) {
                    out.push(origin.clone());
                }
            }
        }
        out
    }

    fn aggregate_fields(&self, name: &str) -> Option<&Rc<ReceiverFields>> {
        self.member_query_proof
            .aggregate_receivers
            .get(&self.capture_scope(name)?)?
            .get(name)
    }
}
