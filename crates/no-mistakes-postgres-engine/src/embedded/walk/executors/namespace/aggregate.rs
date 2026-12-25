use super::{super::ScopeVisitor, EscapeKind, Origin};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use std::rc::Rc;

type ReceiverFields = FxHashMap<String, Vec<Origin>>;
pub(super) type AggregateReceivers = FxHashMap<u32, FxHashMap<String, Rc<ReceiverFields>>>;

pub(super) fn is_plain_object(object: &ObjectExpression<'_>) -> bool {
    object.properties.iter().all(|property| {
        matches!(property, ObjectPropertyKind::ObjectProperty(prop) if !prop.key.is_computed())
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
                let fields = object
                    .properties
                    .iter()
                    .filter_map(|property| {
                        let ObjectPropertyKind::ObjectProperty(property) = property else {
                            return None;
                        };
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

    pub(super) fn aggregate_all_origins(&self, receiver: &Expression<'_>) -> Vec<Origin> {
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

    pub(in crate::embedded::walk) fn begin_call_objects(
        &mut self,
        call: &CallExpression<'_>,
        has_inventory_invocation: bool,
    ) -> Vec<(u32, bool)> {
        if !self.executor_options.preserve_sql_receiver_identity {
            return Vec::new();
        }
        let trusted = self.is_trusted_inventory_call(call);
        if !trusted
            && (!has_inventory_invocation || super::arguments::known_member_mutator(&call.callee))
        {
            return Vec::new();
        }
        let (mut guards, span) = (Vec::new(), (call.span.start, call.span.end));
        for argument in &call.arguments {
            let Some(Expression::ObjectExpression(obj)) =
                argument.as_expression().map(unwrap_ts_wrappers)
            else {
                continue;
            };
            if !is_plain_object(obj) {
                continue;
            }
            if trusted {
                self.member_query_proof
                    .exempt_object_spans
                    .insert(obj.span.start);
            } else {
                self.member_query_proof
                    .call_object_spans
                    .insert(obj.span.start, span);
            }
            guards.push((obj.span.start, trusted));
        }
        guards
    }

    pub(in crate::embedded::walk) fn end_call_objects(&mut self, guards: Vec<(u32, bool)>) {
        for (span, exempt) in guards {
            let proof = &mut self.member_query_proof;
            if exempt {
                proof.exempt_object_spans.remove(&span);
            } else {
                proof.call_object_spans.remove(&span);
            }
        }
    }

    pub(in crate::embedded::walk) fn revoke_aggregate_values(&mut self, expr: &Expression<'_>) {
        match expr {
            Expression::ObjectExpression(object) => {
                if self
                    .member_query_proof
                    .exempt_object_spans
                    .contains(&object.span.start)
                {
                    return;
                }
                let call_span = self
                    .member_query_proof
                    .call_object_spans
                    .get(&object.span.start)
                    .copied();
                for property in &object.properties {
                    let (value, span) = match property {
                        ObjectPropertyKind::ObjectProperty(value) => (&value.value, call_span),
                        ObjectPropertyKind::MethodProperty(_) => continue,
                        ObjectPropertyKind::SpreadProperty(value) => (&value.argument, None),
                    };
                    self.revoke_receiver_at(value, EscapeKind::Exposed, span);
                }
            }
            Expression::ArrayExpression(array) => {
                for value in array.elements.iter().filter_map(|e| e.as_expression()) {
                    self.revoke_query_receiver(value);
                }
            }
            _ => {}
        }
    }
}
