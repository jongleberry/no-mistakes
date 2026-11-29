use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_identity, unwrap_expr};
use sqlparser::ast::{BinaryOperator, Expr, JoinConstraint};

pub(super) fn record_id_keys(
    predicate: &Expr,
    qualifier: &str,
    sole_local_input: bool,
    out: &mut FxHashSet<*const Expr>,
) -> bool {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(predicate) else {
        return false;
    };
    match op {
        BinaryOperator::And => {
            let left = record_id_keys(left, qualifier, sole_local_input, out);
            let right = record_id_keys(right, qualifier, sole_local_input, out);
            left || right
        }
        BinaryOperator::Eq => id_side(left, right, qualifier, sole_local_input)
            .or_else(|| id_side(right, left, qualifier, sole_local_input))
            .is_some_and(|column| {
                out.insert(std::ptr::from_ref(column));
                true
            }),
        _ => false,
    }
}

fn id_side<'a>(
    value: &'a Expr,
    key: &Expr,
    qualifier: &str,
    sole_local_input: bool,
) -> Option<&'a Expr> {
    let value = unwrap_expr(value);
    let view_id = match value {
        Expr::Identifier(column) => sole_local_input && ident_key(column) == "id",
        Expr::CompoundIdentifier(parts) => {
            matches!(parts.as_slice(), [prefix @ .., table, column]
                if prefix.len() <= 1 && ident_key(table) == qualifier && ident_key(column) == "id")
        }
        _ => false,
    };
    (view_id && independent_key(key, qualifier)).then_some(value)
}

fn independent_key(key: &Expr, qualifier: &str) -> bool {
    match unwrap_expr(key) {
        Expr::CompoundIdentifier(parts) => {
            parts.len() >= 2 && ident_key(&parts[parts.len() - 2]) != qualifier
        }
        Expr::Cast { expr, .. } => independent_key(expr, qualifier),
        Expr::Value(key) => !matches!(key.value, sqlparser::ast::Value::Null),
        _ => false,
    }
}

pub(super) fn using_id(constraint: Option<&JoinConstraint>) -> bool {
    match constraint {
        Some(JoinConstraint::Using(columns) | JoinConstraint::UsingAlias(columns, _)) => {
            matches!(columns.as_slice(), [name] if object_name_identity(name) == "id")
        }
        _ => false,
    }
}
