use super::helpers::eval_object_slot;
use super::ir::expr_key_repr;
use super::{unwrap_keep_non_null, ClientSlot, ClientValue, LocalClientIndex, ResolvedBinding};
use crate::facts::DynamoOpKind;
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::{line_for_offset, prop_key_name};
use crate::ts::visit::TsCollector;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, CallExpression, Expression};
use oxc_syntax::operator::AssignmentOperator;

impl LocalClientIndex {
    pub(in crate::ts) fn eval_init_slot(
        &self,
        imports: &TsDynamoImports,
        init: &Expression<'_>,
        span_start: u32,
    ) -> ClientSlot {
        super::eval::eval_with_index(self, imports, init, span_start)
    }

    pub(super) fn is_stable_key_repr(&self, kr: &str) -> bool {
        match kr.strip_prefix("var:") {
            Some(s) => s.parse::<u32>().ok().is_some_and(|b| self.is_stable_key(b)),
            None => !self.has_eval_or_with,
        }
    }
}

impl<'a> TsCollector<'a> {
    pub(in crate::ts) fn eval_client_expr_for_binding(
        &self,
        init: &Expression<'_>,
        span_start: u32,
    ) -> ClientSlot {
        let bid = self.local_clients.binding_id(span_start);
        self.eval_client_expr(init).with_binding(bid)
    }

    pub(in crate::ts) fn bind_destructure_client_vars(
        &mut self,
        pattern: &BindingPattern<'_>,
        init: &Expression<'_>,
    ) {
        let BindingPattern::ObjectPattern(obj_pat) = pattern else {
            return;
        };
        let unwrapped = unwrap_keep_non_null(init);
        for prop in &obj_pat.properties {
            let key = prop_key_name(&prop.key);
            let base = match unwrapped {
                Expression::Identifier(_) | Expression::ObjectExpression(_) => {
                    self.eval_object_member(unwrapped, key.as_deref(), false)
                }
                _ => ClientSlot::unrelated(),
            };
            let (local, slot) = match &prop.value {
                BindingPattern::BindingIdentifier(id) => (id, base),
                BindingPattern::AssignmentPattern(ap) => {
                    let BindingPattern::BindingIdentifier(id) = &ap.left else {
                        continue;
                    };
                    (id, base.coalesce(self.eval_client_expr(&ap.right)))
                }
                _ => continue,
            };
            let bid = self.local_clients.binding_id(local.span.start);
            let slot = if slot.state == ClientValue::Unrelated {
                self.local_clients
                    .resolved_client_slot(bid)
                    .unwrap_or_else(|| slot.with_binding(bid))
            } else {
                slot.with_binding(bid)
            };
            self.bind_client_var(local.name.as_str().to_owned(), slot);
        }
    }

    pub(in crate::ts) fn assign_client_from_expr(
        &mut self,
        name: &str,
        span_start: u32,
        rhs: &Expression<'_>,
        op: AssignmentOperator,
    ) {
        let bid = self.local_clients.binding_id(span_start);
        let rhs_slot = self.eval_client_expr(rhs);
        let next = match op {
            AssignmentOperator::Assign => rhs_slot,
            AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr => {
                self.lookup_client_slot(name).coalesce(rhs_slot)
            }
            AssignmentOperator::LogicalAnd => {
                if self.lookup_client_slot(name).state != ClientValue::Unrelated
                    || rhs_slot.state != ClientValue::Unrelated
                {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
            _ => ClientSlot::unrelated(),
        };
        self.assign_client_var(name, next.with_binding(bid));
    }

    pub(in crate::ts) fn handle_client_method(
        &mut self,
        call: &CallExpression<'a>,
        receiver: &Expression<'a>,
        optional: bool,
        op: DynamoOpKind,
    ) -> bool {
        let slot = self.eval_client_expr(receiver);
        if slot.wrapper.is_some() {
            return false;
        }
        if !slot.promised
            && (slot.state == ClientValue::Client
                || (slot.state == ClientValue::MaybeClient && optional))
        {
            let arg0 = call.arguments.first().and_then(|a| a.as_expression());
            self.record_op(call.span, op, arg0, None);
            self.walk_nested_call_args(call);
            return true;
        }
        if matches!(slot.state, ClientValue::MaybeClient | ClientValue::Unproven)
            || (slot.promised && slot.state != ClientValue::Unrelated)
        {
            self.unresolved_send_lines
                .push(line_for_offset(self.source, call.span.start as usize));
            self.walk_nested_call_args(call);
            return true;
        }
        false
    }

    fn class_field_target_key_and_base(
        &self,
        object: &Expression<'_>,
        name: &str,
    ) -> Option<(String, ClientSlot)> {
        let (class_span, is_static) = match unwrap_keep_non_null(object) {
            Expression::ThisExpression(_) => self.current_class?,
            Expression::Identifier(id) => match self.local_clients.resolve_ref(id) {
                Some(ResolvedBinding::Class(span)) => (*span, true),
                _ => return None,
            },
            _ => return None,
        };
        let base = self
            .local_clients
            .class_field_slot(class_span, is_static, name)?;
        if base.state != ClientValue::MaybeClient {
            return None;
        }
        Some((format!("\0field:{class_span}:{is_static}:{name}"), base))
    }
}

include!("bind_members.rs");
include!("bind_narrowed.rs");
