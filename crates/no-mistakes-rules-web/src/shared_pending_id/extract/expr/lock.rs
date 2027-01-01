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
        Expression::BinaryExpression(bin) => binary_global_lock(bin, scope, scoping, out),
        Expression::LogicalExpression(log) => {
            let l = is_global_lock_expr(&log.left, scope, scoping, out);
            let r = is_global_lock_expr(&log.right, scope, scoping, out);
            l || r
        }
        Expression::CallExpression(call) => call_global_lock(call, scope, scoping, out),
        Expression::UnaryExpression(u) => double_not_global_lock(u, scope, scoping, out),
        Expression::Identifier(id) => ident_global_lock(id, scope, scoping, out),
        Expression::StaticMemberExpression(_) => member_global_lock(expr, scope, scoping, out),
        _ => false,
    }
}

fn binary_global_lock(
    bin: &oxc_ast::ast::BinaryExpression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    out: &mut Vec<ValueSource>,
) -> bool {
    let is_neq = matches!(
        bin.operator,
        BinaryOperator::StrictInequality | BinaryOperator::Inequality
    );
    if is_neq {
        let target = if is_clear_literal(&bin.right) {
            Some(&bin.left)
        } else if is_clear_literal(&bin.left) {
            Some(&bin.right)
        } else {
            None
        };
        if let Some(src) = target.and_then(|t| resolve_source(t, scope, scoping)) {
            out.push(src);
            return true;
        }
    }
    let l = is_global_lock_expr(&bin.left, scope, scoping, out);
    let r = is_global_lock_expr(&bin.right, scope, scoping, out);
    l || r
}

fn call_global_lock(
    call: &oxc_ast::ast::CallExpression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    out: &mut Vec<ValueSource>,
) -> bool {
    let Expression::Identifier(id) = unwrap_expr(&call.callee) else {
        return false;
    };
    let is_global_bool = id.name == "Boolean"
        && scoping
            .get_reference(id.reference_id())
            .symbol_id()
            .is_none();
    if !is_global_bool {
        return false;
    }
    let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) else {
        return false;
    };
    let Some(src) = resolve_source(arg, scope, scoping) else {
        return false;
    };
    out.push(src);
    true
}

fn double_not_global_lock(
    u: &oxc_ast::ast::UnaryExpression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    out: &mut Vec<ValueSource>,
) -> bool {
    if u.operator != UnaryOperator::LogicalNot {
        return false;
    }
    let Expression::UnaryExpression(inner) = unwrap_expr(&u.argument) else {
        return false;
    };
    if inner.operator != UnaryOperator::LogicalNot {
        return false;
    }
    let Some(src) = resolve_source(&inner.argument, scope, scoping) else {
        return false;
    };
    out.push(src);
    true
}

fn ident_global_lock(
    id: &oxc_ast::ast::IdentifierReference<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    out: &mut Vec<ValueSource>,
) -> bool {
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

fn member_global_lock(
    expr: &Expression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    out: &mut Vec<ValueSource>,
) -> bool {
    let Some(src) = resolve_source(expr, scope, scoping) else {
        return false;
    };
    if matches!(
        src,
        ValueSource::TransitionPending(_) | ValueSource::GlobalBusyOf(_)
    ) {
        out.push(src);
        return true;
    }
    false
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
        Expression::StaticMemberExpression(_) => {
            if let Some(src) = resolve_source(expr, scope, scoping) {
                out.push(src);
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
