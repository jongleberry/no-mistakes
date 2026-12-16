use crate::idents::{ident_key, unwrap_expr};
use crate::statements::{SqlBoundItem, SqlBoundItemKind};
use sqlparser::ast::{BinaryOperator, Expr, Value};

/// Defer schema-qualified references to a sole unaliased bare table.
/// An unresolved reference may belong to an enclosing query.
pub(super) fn collect(expr: &Expr, items: &mut [SqlBoundItem]) {
    let [item] = items else { return };
    let SqlBoundItemKind::Table(name) = &item.kind else {
        return;
    };
    if item.alias_explicit {
        return;
    }
    let parts = crate::decoded_parts(name);
    let [table] = parts.as_slice() else { return };
    let Expr::BinaryOp { left, op, right } = unwrap_expr(expr) else {
        return;
    };
    if *op == BinaryOperator::And {
        collect(left, items);
        collect(right, items);
    } else if *op == BinaryOperator::Eq {
        for (target, value) in [(left, right), (right, left)] {
            let Expr::CompoundIdentifier(ids) = unwrap_expr(target) else {
                continue;
            };
            if let [schema, relation, column] = ids.as_slice() {
                if ident_key(relation) == *table
                    && matches!(unwrap_expr(value), Expr::Value(v) if matches!(v.value, Value::Placeholder(_) | Value::Number(_, _) | Value::SingleQuotedString(_)))
                {
                    item.qualified_values
                        .push((format!("{schema}.{relation}"), ident_key(column)));
                }
            }
        }
    }
}
