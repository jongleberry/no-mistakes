use super::{ClientSlot, ResolvedObject};
use crate::ts::imports::{is_client_symbol, TsDynamoImports};
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use oxc_ast::ast::{Expression, IdentifierReference, UnaryOperator};
use oxc_syntax::operator::AssignmentOperator;
use rustc_hash::FxHashMap;

pub(in crate::ts) fn unwrap_keep_non_null<'s, 'a>(
    mut expr: &'s Expression<'a>,
) -> &'s Expression<'a> {
    for _ in 0..8 {
        match expr {
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSTypeAssertion(t) => expr = &t.expression,
            _ => break,
        }
    }
    expr
}

pub(in crate::ts) fn is_global_id(
    id: &IdentifierReference<'_>,
    bindings: &FxHashMap<u32, u32>,
) -> bool {
    !bindings.contains_key(&id.span.start)
}

pub(in crate::ts) fn is_global_undefined(
    expr: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
) -> bool {
    match unwrap_keep_non_null(expr) {
        Expression::Identifier(id) => id.name == "undefined" && is_global_id(id, bindings),
        Expression::UnaryExpression(u) => u.operator == UnaryOperator::Void,
        _ => false,
    }
}

pub(in crate::ts) fn is_absence_literal(
    expr: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
) -> bool {
    matches!(unwrap_keep_non_null(expr), Expression::NullLiteral(_))
        || is_global_undefined(expr, bindings)
}

pub(in crate::ts) fn is_safe_assign_op(op: AssignmentOperator) -> bool {
    matches!(
        op,
        AssignmentOperator::Assign
            | AssignmentOperator::LogicalNullish
            | AssignmentOperator::LogicalOr
    )
}

pub(in crate::ts) fn static_member_key(expr: &Expression<'_>) -> Option<String> {
    match unwrap_keep_non_null(expr) {
        Expression::StringLiteral(s) => Some(js_literal(s).into_owned()),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
            .quasis
            .first()
            .and_then(|q| q.value.cooked.map(|_| template_quasi_text(q).into_owned())),
        _ => None,
    }
}

pub(in crate::ts) fn is_sdk_client_class(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> bool {
    match unwrap_keep_non_null(expr) {
        Expression::Identifier(id) => bindings
            .get(&id.span.start)
            .is_some_and(|b| imports.sdk_client_bindings.contains(b)),
        Expression::StaticMemberExpression(m) => {
            matches!(&m.object, Expression::Identifier(id)
                if bindings.get(&id.span.start).is_some_and(|b| imports.sdk_namespace_bindings.contains(b)))
                && is_client_symbol(m.property.name.as_str())
        }
        _ => false,
    }
}

pub(in crate::ts) fn is_direct_client_init(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> bool {
    match unwrap_keep_non_null(expr) {
        Expression::NewExpression(new) => is_sdk_client_class(&new.callee, imports, bindings),
        Expression::CallExpression(call) => matches!(
            &call.callee,
            Expression::StaticMemberExpression(m)
                if m.property.name == "from" && is_sdk_client_class(&m.object, imports, bindings)
        ),
        _ => false,
    }
}

pub(super) fn eval_object_slot(
    obj: &ResolvedObject,
    key: Option<&str>,
    optional: bool,
) -> ClientSlot {
    match key {
        Some(k) => {
            if let Some(slot) = obj.static_props.get(k) {
                slot.clone().downgrade_optional(optional)
            } else if obj.static_non_client.contains(k) && !obj.has_dynamic_writes {
                ClientSlot::unrelated()
            } else if obj.homogeneous && obj.has_dynamic_writes {
                ClientSlot::maybe_with_wrapper(obj.homogeneous_wrapper.clone())
            } else if obj.has_any_client {
                ClientSlot::unproven()
            } else {
                ClientSlot::unrelated()
            }
        }
        None if obj.homogeneous && obj.has_any_client => {
            ClientSlot::maybe_with_wrapper(obj.homogeneous_wrapper.clone())
        }
        None if obj.has_any_client => ClientSlot::unproven(),
        None => ClientSlot::unrelated(),
    }
}
