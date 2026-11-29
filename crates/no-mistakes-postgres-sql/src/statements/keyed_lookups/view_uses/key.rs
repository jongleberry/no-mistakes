use crate::idents::{ident_key, object_name_identity, unwrap_expr};
use sqlparser::ast::{BinaryOperator, Expr, JoinConstraint};

pub(super) fn id_key<'a>(
    predicate: &'a Expr,
    qualifier: &str,
    sole_local_input: bool,
) -> Option<&'a Expr> {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(predicate) else {
        return None;
    };
    match op {
        BinaryOperator::And => id_key(left, qualifier, sole_local_input)
            .or_else(|| id_key(right, qualifier, sole_local_input)),
        BinaryOperator::Eq => id_side(left, right, qualifier, sole_local_input)
            .or_else(|| id_side(right, left, qualifier, sole_local_input)),
        _ => None,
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
    if !view_id {
        return None;
    }
    match unwrap_expr(key) {
        // A key proved to come from another relation. Other key expressions need
        // scope and binding evidence before treating their ID test as exempt.
        Expr::CompoundIdentifier(parts)
            if parts.len() >= 2 && ident_key(&parts[parts.len() - 2]) != qualifier =>
        {
            Some(value)
        }
        Expr::Value(key) if !matches!(key.value, sqlparser::ast::Value::Null) => Some(value),
        _ => None,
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
