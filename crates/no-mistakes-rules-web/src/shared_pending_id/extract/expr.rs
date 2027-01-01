//! Expression helpers for row keys, equality checks, clears, and global locks.

mod clear;
mod lock;

pub(super) use clear::{is_block_conditional_clear, is_conditional_clear};
pub(super) use lock::{collect_bare_global_locks, is_global_lock_expr};

use super::super::facts::{RowKey, SlotKey, ValueSource};
use super::state::UnitScope;
use oxc_ast::ast::{BinaryOperator, Expression, UnaryOperator};
use oxc_semantic::{Scoping, SymbolId};

pub(super) fn unwrap_expr<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        expr = expr.without_parentheses();
        match expr {
            Expression::TSAsExpression(e) => expr = &e.expression,
            Expression::TSNonNullExpression(e) => expr = &e.expression,
            Expression::TSSatisfiesExpression(e) => expr = &e.expression,
            _ => break,
        }
    }
    expr
}

pub(super) fn symbol_of(expr: &Expression<'_>, scoping: &Scoping) -> Option<SymbolId> {
    match unwrap_expr(expr) {
        Expression::Identifier(id) => scoping.get_reference(id.reference_id()).symbol_id(),
        _ => None,
    }
}

pub(super) fn is_sym(expr: &Expression<'_>, sym: SymbolId, scoping: &Scoping) -> bool {
    symbol_of(expr, scoping) == Some(sym)
}

pub(super) fn is_clear_literal(expr: &Expression<'_>) -> bool {
    match unwrap_expr(expr) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => id.name == "undefined",
        Expression::StringLiteral(s) => s.value.is_empty(),
        Expression::UnaryExpression(u) => u.operator == UnaryOperator::Void,
        _ => false,
    }
}

pub(super) fn is_bool_literal(expr: &Expression<'_>) -> bool {
    matches!(unwrap_expr(expr), Expression::BooleanLiteral(_))
}

pub(super) fn extract_row_key(expr: &Expression<'_>, scoping: &Scoping) -> Option<RowKey> {
    match unwrap_expr(expr) {
        Expression::StringLiteral(s) => Some(RowKey::Literal(format!(
            "s:{}",
            no_mistakes_core::ast::js_literal(s)
        ))),
        Expression::NumericLiteral(n) => Some(RowKey::Literal(format!(
            "n:{}",
            n.raw.as_deref().unwrap_or("")
        ))),
        Expression::Identifier(id) => {
            if matches!(id.name.as_str(), "undefined" | "null") {
                return None;
            }
            let sym = scoping.get_reference(id.reference_id()).symbol_id()?;
            Some(RowKey::Path(format!("sym:{}", sym.index()), Vec::new()))
        }
        Expression::StaticMemberExpression(m) => {
            let mut props = vec![m.property.name.to_string()];
            let mut cur = unwrap_expr(&m.object);
            loop {
                match cur {
                    Expression::StaticMemberExpression(inner) => {
                        props.push(inner.property.name.to_string());
                        cur = unwrap_expr(&inner.object);
                    }
                    Expression::Identifier(id) => {
                        let sym = scoping.get_reference(id.reference_id()).symbol_id()?;
                        props.reverse();
                        return Some(RowKey::Path(format!("sym:{}", sym.index()), props));
                    }
                    _ => return None,
                }
            }
        }
        _ => None,
    }
}

pub(super) fn eq_operands<'a>(
    expr: &'a Expression<'a>,
) -> Option<(&'a Expression<'a>, &'a Expression<'a>, bool)> {
    let Expression::BinaryExpression(bin) = unwrap_expr(expr) else {
        return None;
    };
    let is_eq = match bin.operator {
        BinaryOperator::StrictEquality | BinaryOperator::Equality => true,
        BinaryOperator::StrictInequality | BinaryOperator::Inequality => false,
        _ => return None,
    };
    Some((&bin.left, &bin.right, is_eq))
}

pub(super) fn resolve_source(
    expr: &Expression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
) -> Option<ValueSource> {
    match unwrap_expr(expr) {
        Expression::Identifier(id) => {
            let sym = scoping.get_reference(id.reference_id()).symbol_id()?;
            scope.lookup_value(sym)
        }
        Expression::StaticMemberExpression(member) => {
            let sym = symbol_of(&member.object, scoping)?;
            let slot = SlotKey::Named(member.property.name.to_string());
            if let Some(call_id) = scope.lookup_whole_hook(sym) {
                Some(ValueSource::HookSlot { call_id, slot })
            } else {
                scope.prop_syms.get(&sym).map(|prop| ValueSource::PropSlot {
                    prop: prop.clone(),
                    slot,
                })
            }
        }
        _ => None,
    }
}
