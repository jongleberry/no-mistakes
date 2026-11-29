use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_identity, relation_part_key, unwrap_expr};
use sqlparser::ast::{BinaryOperator, Expr, Ident, JoinConstraint, ObjectName, TableAlias};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum KeyProof {
    None,
    Bare,
    Qualified,
}

pub(super) fn proof(
    constraint: Option<&JoinConstraint>,
    selection: Option<(&Expr, bool)>,
    qualifiers: &[String],
    out: &mut FxHashSet<*const Expr>,
) -> KeyProof {
    let join = if using_id(constraint) {
        KeyProof::Qualified
    } else if let Some(JoinConstraint::On(predicate)) = constraint {
        record_id_keys(predicate, qualifiers, false, out)
    } else {
        KeyProof::None
    };
    let filter = selection.map_or(KeyProof::None, |(predicate, sole)| {
        record_id_keys(predicate, qualifiers, sole, out)
    });
    join.max(filter)
}

fn record_id_keys(
    predicate: &Expr,
    qualifiers: &[String],
    sole_local_input: bool,
    out: &mut FxHashSet<*const Expr>,
) -> KeyProof {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(predicate) else {
        return KeyProof::None;
    };
    match op {
        BinaryOperator::And => {
            let left = record_id_keys(left, qualifiers, sole_local_input, out);
            let right = record_id_keys(right, qualifiers, sole_local_input, out);
            left.max(right)
        }
        BinaryOperator::Eq => id_side(left, right, qualifiers, sole_local_input)
            .or_else(|| id_side(right, left, qualifiers, sole_local_input))
            .map_or(KeyProof::None, |column| {
                out.insert(std::ptr::from_ref(column));
                if matches!(column, Expr::Identifier(_)) {
                    KeyProof::Bare
                } else {
                    KeyProof::Qualified
                }
            }),
        _ => KeyProof::None,
    }
}

fn id_side<'a>(
    value: &'a Expr,
    key: &Expr,
    qualifiers: &[String],
    sole_local_input: bool,
) -> Option<&'a Expr> {
    let value = unwrap_expr(value);
    let view_id = match value {
        Expr::Identifier(column) => sole_local_input && ident_key(column) == "id",
        Expr::CompoundIdentifier(parts) => {
            parts.last().is_some_and(|column| ident_key(column) == "id")
                && column_qualifier(parts).is_some_and(|qualified| qualifiers.contains(&qualified))
        }
        _ => false,
    };
    (view_id && independent_key(key, qualifiers)).then_some(value)
}

fn independent_key(key: &Expr, qualifiers: &[String]) -> bool {
    match unwrap_expr(key) {
        Expr::CompoundIdentifier(parts) => {
            column_qualifier(parts).is_some_and(|qualified| !qualifiers.contains(&qualified))
        }
        Expr::Cast { expr, .. }
        | Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Plus | sqlparser::ast::UnaryOperator::Minus,
            expr,
        } => independent_key(expr, qualifiers),
        Expr::BinaryOp {
            left,
            op:
                BinaryOperator::Plus
                | BinaryOperator::Minus
                | BinaryOperator::Multiply
                | BinaryOperator::Divide
                | BinaryOperator::Modulo
                | BinaryOperator::PGExp,
            right,
        } => independent_key(left, qualifiers) && independent_key(right, qualifiers),
        Expr::TypedString(typed) => !matches!(typed.value.value, sqlparser::ast::Value::Null),
        Expr::Value(key) => !matches!(key.value, sqlparser::ast::Value::Null),
        _ => false,
    }
}

fn column_qualifier(parts: &[Ident]) -> Option<String> {
    let (_, qualifiers) = parts.split_last()?;
    (!qualifiers.is_empty()).then(|| {
        qualifiers
            .iter()
            .map(|part| relation_part_key(&ident_key(part)))
            .collect::<Vec<_>>()
            .join(".")
    })
}

pub(super) fn relation_qualifiers(
    relation: &ObjectName,
    alias: Option<&TableAlias>,
    short: &str,
) -> Vec<String> {
    let short = relation_part_key(short);
    if alias.is_none() && relation.0.len() > 1 {
        return vec![short, object_name_identity(relation)];
    }
    vec![short]
}

fn using_id(constraint: Option<&JoinConstraint>) -> bool {
    match constraint {
        Some(JoinConstraint::Using(columns) | JoinConstraint::UsingAlias(columns, _)) => {
            matches!(columns.as_slice(), [name] if object_name_identity(name) == "id")
        }
        _ => false,
    }
}
