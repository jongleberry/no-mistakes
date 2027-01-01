//! Global serialization guard recognition (`state !== null`, `Boolean(state)`, `isPending`).

use super::super::super::facts::ValueSource;
use super::super::state::UnitScope;
use super::{is_clear_literal, resolve_source, unwrap_expr};
use oxc_ast::ast::{BinaryOperator, Expression, LogicalOperator, UnaryOperator};
use oxc_semantic::Scoping;

pub(in super::super) fn is_global_lock_expr(
    expr: &Expression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    out: &mut Vec<ValueSource>,
) -> bool {
    match unwrap_expr(expr) {
        Expression::BinaryExpression(bin) => {
            if matches!(
                bin.operator,
                BinaryOperator::StrictInequality | BinaryOperator::Inequality
            ) {
                if is_clear_literal(&bin.right) {
                    if let Some(src) = resolve_source(&bin.left, scope, scoping) {
                        out.push(src);
                        return true;
                    }
                }
                if is_clear_literal(&bin.left) {
                    if let Some(src) = resolve_source(&bin.right, scope, scoping) {
                        out.push(src);
                        return true;
                    }
                }
            }
            let l = is_global_lock_expr(&bin.left, scope, scoping, out);
            let r = is_global_lock_expr(&bin.right, scope, scoping, out);
            l || r
        }
        Expression::LogicalExpression(log) => {
            let l = is_global_lock_expr(&log.left, scope, scoping, out);
            let r = is_global_lock_expr(&log.right, scope, scoping, out);
            l || r
        }
        Expression::CallExpression(call) => {
            if let Expression::Identifier(id) = unwrap_expr(&call.callee) {
                if id.name == "Boolean"
                    && scoping
                        .get_reference(id.reference_id())
                        .symbol_id()
                        .is_none()
                {
                    if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
                        if let Some(src) = resolve_source(arg, scope, scoping) {
                            out.push(src);
                            return true;
                        }
                    }
                }
            }
            false
        }
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
            if let Expression::UnaryExpression(inner) = unwrap_expr(&u.argument) {
                if inner.operator == UnaryOperator::LogicalNot {
                    if let Some(src) = resolve_source(&inner.argument, scope, scoping) {
                        out.push(src);
                        return true;
                    }
                }
            }
            false
        }
        Expression::Identifier(id) => {
            let Some(sym) = scoping.get_reference(id.reference_id()).symbol_id() else {
                return false;
            };
            let mut found = false;
            if let Some(locks) = scope.global_lock_aliases.get(&sym) {
                out.extend(locks.iter().cloned());
                found = true;
            }
            if let Some(src) = scope.lookup_value(sym) {
                if matches!(
                    src,
                    ValueSource::TransitionPending(_) | ValueSource::GlobalBusyOf(_)
                ) {
                    out.push(src);
                    found = true;
                }
            }
            found
        }
        Expression::StaticMemberExpression(_) => {
            if let Some(src) = resolve_source(expr, scope, scoping) {
                if matches!(
                    src,
                    ValueSource::TransitionPending(_) | ValueSource::GlobalBusyOf(_)
                ) {
                    out.push(src);
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

pub(in super::super) fn collect_bare_global_locks(
    expr: &Expression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    out: &mut Vec<ValueSource>,
) {
    match unwrap_expr(expr) {
        Expression::Identifier(id) => {
            if let Some(sym) = scoping.get_reference(id.reference_id()).symbol_id() {
                if let Some(src) = scope.lookup_value(sym) {
                    out.push(src);
                }
                if let Some(locks) = scope.global_lock_aliases.get(&sym) {
                    out.extend(locks.iter().cloned());
                }
            }
        }
        Expression::LogicalExpression(log) if log.operator == LogicalOperator::Or => {
            collect_bare_global_locks(&log.left, scope, scoping, out);
            collect_bare_global_locks(&log.right, scope, scoping, out);
        }
        _ => {
            is_global_lock_expr(expr, scope, scoping, out);
        }
    }
}
