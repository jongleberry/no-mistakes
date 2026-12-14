use super::super::absent::DelayFlag;
use super::super::{ArgumentValue, Projector};
use super::ast::{InstancePropertyEvidence, InstancePropertyValue};
use super::{scope, InstanceWalk};
use oxc_ast::ast::{Argument, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use serde_json::Value;

type DelayEntry = (String, Option<InstancePropertyValue>);

impl<'a> Projector<'a, '_> {
    pub(super) fn fold_assign_chain(
        &mut self,
        assign_call_id: NodeId,
        ev: &mut InstancePropertyEvidence,
        walk: &mut InstanceWalk,
    ) {
        if !walk.visited.insert(assign_call_id) {
            ev.alias();
            return;
        }
        let AstKind::CallExpression(call) = self.semantic.nodes().kind(assign_call_id) else {
            return;
        };
        self.fold_assign_sources(&call.arguments[1..], ev);
        let (call_span, parent_id) =
            super::ast::non_transparent_parent(self.semantic, assign_call_id);
        if let AstKind::CallExpression(parent) = self.semantic.nodes().kind(parent_id) {
            if super::ast::is_unshadowed_object_assign(self.semantic, &parent.callee)
                && parent
                    .arguments
                    .first()
                    .is_some_and(|arg| arg.span() == call_span)
            {
                self.fold_assign_chain(parent_id, ev, walk);
                return;
            }
            ev.escape();
            return;
        }
        self.absorb_assigned_binding(call_span, parent_id, ev, walk);
    }

    fn absorb_assigned_binding(
        &mut self,
        call_span: oxc_span::Span,
        parent_id: NodeId,
        ev: &mut InstancePropertyEvidence,
        walk: &mut InstanceWalk,
    ) {
        match self.semantic.nodes().kind(parent_id) {
            AstKind::ThrowStatement(_) | AstKind::ExpressionStatement(_) => {}
            AstKind::VariableDeclarator(decl)
                if decl
                    .init
                    .as_ref()
                    .is_some_and(|init| init.span() == call_span) =>
            {
                if scope::stable_const_alias(self.semantic, decl, parent_id) {
                    self.enqueue_binding(decl, parent_id, ev, walk);
                } else {
                    ev.alias();
                }
            }
            AstKind::AssignmentExpression(assign) if assign.right.span() == call_span => {
                ev.alias();
            }
            _ => ev.escape(),
        }
    }

    pub(super) fn fold_assign_sources(
        &mut self,
        sources: &'a [Argument<'a>],
        ev: &mut InstancePropertyEvidence,
    ) {
        for source in sources {
            let Some(entries) = source
                .as_expression()
                .and_then(|expr| self.closed_object_expr(expr, 0))
                .and_then(|object| self.closed_object_delay_entries(object))
            else {
                ev.escape();
                continue;
            };
            for (key, value) in entries {
                match value {
                    Some(value) => ev.record_write(key, value),
                    None => ev.invalidate_key(Some(&key)),
                }
            }
        }
    }

    fn closed_object_delay_entries(
        &mut self,
        object: &'a ObjectExpression<'a>,
    ) -> Option<Vec<DelayEntry>> {
        let mut entries = Vec::with_capacity(object.properties.len());
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let key = (!property.key.is_computed())
                .then(|| crate::ast::property_key_name(&property.key))
                .flatten()
                .filter(|k| k != "__proto__" && k.len() <= 128)?;
            entries.push((key.into_owned(), self.classify_delay_value(&property.value)));
        }
        Some(entries)
    }

    pub(super) fn classify_delay_value(
        &mut self,
        expr: &Expression<'a>,
    ) -> Option<InstancePropertyValue> {
        match self.delay_flag(expr, 0) {
            DelayFlag::Absent => return Some(InstancePropertyValue::AbsentOrNonFinite),
            DelayFlag::NonNumeric => return Some(InstancePropertyValue::Invalid),
            DelayFlag::Incomplete => return None,
            DelayFlag::Other | DelayFlag::NeedsNumber => {}
        }
        match self.value(expr, 0) {
            ArgumentValue::Scalar(Value::Number(num))
                if num.as_f64().is_some_and(|n| n.is_finite() && n > 0.0) =>
            {
                Some(InstancePropertyValue::Positive)
            }
            ArgumentValue::Unknown if self.remaining == 0 => None,
            ArgumentValue::Unknown => Some(InstancePropertyValue::Positive),
            _ => Some(InstancePropertyValue::Invalid),
        }
    }
}
