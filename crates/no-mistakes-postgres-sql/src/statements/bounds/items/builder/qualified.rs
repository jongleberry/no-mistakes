use super::{Condition, SqlBoundItem, SqlBoundItemKind};
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{BinaryOperator, Expr, Ident, Value};

/// A joined output requires a literal. A shared bind may already be typed by another expression.
/// A string or wider numeric operand could select a user-defined overload.
fn integer_operand(expr: &Expr, standalone: bool) -> bool {
    let Expr::Value(value) = unwrap_expr(expr) else {
        return false;
    };
    match &value.value {
        Value::Placeholder(_) => standalone,
        Value::Number(raw, _) => raw.parse::<i32>().is_ok(),
        _ => false,
    }
}

pub(super) fn collect(expr: &Expr, items: &mut [SqlBoundItem], conditions: &[Condition<'_>]) {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(expr) else {
        return;
    };
    if *op == BinaryOperator::And {
        collect(left, items, conditions);
        collect(right, items, conditions);
    } else if *op == BinaryOperator::Eq {
        for (target, value) in [(left, right), (right, left)] {
            if let Expr::CompoundIdentifier(ids) = unwrap_expr(target) {
                if integer_operand(value, conditions.is_empty()) {
                    record(ids, items, conditions);
                }
            }
        }
    }
}

fn record(ids: &[Ident], items: &mut [SqlBoundItem], conditions: &[Condition<'_>]) {
    match (ids, conditions) {
        ([schema, relation, column], []) => {
            let [item] = items else { return };
            let SqlBoundItemKind::Table(name) = &item.kind else {
                return;
            };
            if !item.alias_explicit && crate::decoded_parts(name) == [ident_key(relation)] {
                item.qualified_values
                    .push((Some(format!("{schema}.{relation}")), ident_key(column)));
            }
        }
        // Only a sole joined table shares the entire bare-column ownership scope.
        ([alias, column], [Condition::Hide(range, name, true)])
            if range == &(0..items.len()) && ident_key(alias) == *name =>
        {
            for item in items {
                if matches!(item.kind, SqlBoundItemKind::Table(_)) {
                    item.qualified_values.push((None, ident_key(column)));
                }
            }
        }
        _ => {}
    }
}
