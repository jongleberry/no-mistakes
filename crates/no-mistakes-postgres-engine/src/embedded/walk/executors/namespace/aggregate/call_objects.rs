use super::{super::EscapeKind, is_plain_object, ScopeVisitor};
use crate::embedded::walk::inventory_helpers::ExecutorSlot;
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

fn collect_trusted_objects(expr: &Expression<'_>, out: &mut Vec<u32>) {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(obj) => out.push(obj.span.start),
        Expression::ConditionalExpression(cond) => {
            collect_trusted_objects(&cond.consequent, out);
            collect_trusted_objects(&cond.alternate, out);
        }
        Expression::LogicalExpression(logic) => {
            collect_trusted_objects(&logic.left, out);
            collect_trusted_objects(&logic.right, out);
        }
        _ => {}
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn begin_call_objects(
        &mut self,
        call: &CallExpression<'_>,
        invocations: std::ops::Range<usize>,
    ) -> Vec<(u32, bool)> {
        if !self.executor_options.preserve_sql_receiver_identity {
            return Vec::new();
        }
        let trusted = self.is_trusted_inventory_call(call);
        if !trusted
            && (invocations.is_empty()
                || super::super::arguments::known_member_mutator(&call.callee))
        {
            return Vec::new();
        }
        let (mut guards, span) = (Vec::new(), (call.span.start, call.span.end));
        if trusted {
            let mut spans = Vec::new();
            for argument in &call.arguments {
                if let Some(expr) = argument.as_expression() {
                    collect_trusted_objects(expr, &mut spans);
                }
            }
            for obj_span in spans {
                self.member_query_proof.exempt_object_spans.insert(obj_span);
                guards.push((obj_span, true));
            }
            return guards;
        }
        for (index, argument) in call.arguments.iter().enumerate() {
            let Some(Expression::ObjectExpression(obj)) =
                argument.as_expression().map(unwrap_ts_wrappers)
            else {
                continue;
            };
            if !is_plain_object(obj) {
                continue;
            }
            let keys: FxHashSet<String> = self.inventory_helper_invocations[invocations.clone()]
                .iter()
                .filter_map(|inv| match &inv.slot {
                    Some(ExecutorSlot::OptionProperty(arg_i, key)) if *arg_i == index => {
                        Some(key.clone())
                    }
                    _ => None,
                })
                .collect();
            if keys.is_empty() {
                continue;
            }
            self.member_query_proof
                .call_object_spans
                .insert(obj.span.start, (span, keys));
            guards.push((obj.span.start, false));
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
                let entry = self
                    .member_query_proof
                    .call_object_spans
                    .get(&object.span.start)
                    .cloned();
                for (prop_idx, property) in object.properties.iter().enumerate() {
                    let (value, span) = match property {
                        ObjectPropertyKind::ObjectProperty(prop) => {
                            let span = entry.as_ref().and_then(|(call_span, keys)| {
                                let name =
                                    prop.key.static_name().filter(|_| !prop.key.is_computed())?;
                                let key = name.as_str()?;
                                keys.contains(key).then_some(*call_span)
                            });
                            (&prop.value, span)
                        }
                        ObjectPropertyKind::MethodProperty(_) => continue,
                        ObjectPropertyKind::SpreadProperty(value) => {
                            let span = entry.as_ref().and_then(|(call_span, keys)| {
                                let rest = &object.properties[prop_idx + 1..];
                                if crate::embedded::walk::inventory_helpers::rest_is_opaque(rest) {
                                    return None;
                                }
                                let arg = crate::embedded::walk::inventory_helpers::unwrap_empty_object_fallback(&value.argument);
                                let Expression::Identifier(id) = arg else {
                                    return None;
                                };
                                let vars = crate::embedded::walk::transaction::options::option_vars(
                                    self, id,
                                );
                                let kept = vars.iter().any(|(_, prop_name)| {
                                    keys.contains(prop_name)
                                        && !crate::embedded::walk::inventory_helpers::rest_shadows_key(rest, prop_name)
                                });
                                kept.then_some(*call_span)
                            });
                            (&value.argument, span)
                        }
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
