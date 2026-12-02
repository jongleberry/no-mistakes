use crate::fx::FxHashSet;
use crate::idents::{
    function_arg_expr, ident_key, object_name_ident, relation_part_key, relation_suffix_key,
    unwrap_expr,
};
use sqlparser::ast::{BinaryOperator, Expr, Ident, JoinConstraint};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum KeyProof {
    None,
    Bare,
    Qualified,
}

pub(super) struct KeyTarget<'a> {
    pub(super) qualifiers: &'a [&'a str],
    pub(super) unaliased: Option<&'a str>,
    pub(super) allow_bare: bool,
    pub(super) depends_on_view: &'a dyn Fn(&str, &str) -> bool,
}

pub(super) fn proof(
    predicate: &Expr,
    target: &KeyTarget<'_>,
    out: &mut FxHashSet<*const Expr>,
) -> KeyProof {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(predicate) else {
        return KeyProof::None;
    };
    match op {
        BinaryOperator::And => {
            let left = proof(left, target, out);
            let right = proof(right, target, out);
            left.max(right)
        }
        BinaryOperator::Eq => id_side(left, right, target)
            .or_else(|| id_side(right, left, target))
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

fn id_side<'a>(value: &'a Expr, key: &Expr, target: &KeyTarget<'_>) -> Option<&'a Expr> {
    let value = unwrap_expr(value);
    let view_id = match value {
        Expr::Identifier(column) => target.allow_bare && ident_key(column) == "id",
        Expr::CompoundIdentifier(parts) => {
            parts.last().is_some_and(|column| ident_key(column) == "id")
                && column_qualifier(parts)
                    .is_some_and(|qualified| target.qualifiers.contains(&qualified.as_str()))
        }
        _ => false,
    };
    (view_id && independent_key(key, target)).then_some(value)
}

fn independent_key(key: &Expr, target: &KeyTarget<'_>) -> bool {
    match unwrap_expr(key) {
        Expr::CompoundIdentifier(parts) => column_qualifier(parts).is_some_and(|qualified| {
            !target.qualifiers.contains(&qualified.as_str())
                && target.unaliased != Some(relation_suffix_key(&qualified))
                && parts
                    .last()
                    .is_some_and(|column| !(target.depends_on_view)(&qualified, &ident_key(column)))
        }),
        Expr::Cast { expr, .. }
        | Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Plus | sqlparser::ast::UnaryOperator::Minus,
            expr,
        } => independent_key(expr, target),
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
        } => independent_key(left, target) && independent_key(right, target),
        Expr::Function(function) => super::super::function_clauses::coalesce_arguments(function)
            .is_some_and(|args| {
                args.iter().all(|arg| {
                    function_arg_expr(arg).is_some_and(|expr| independent_key(expr, target))
                })
            }),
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

pub(super) fn using_columns(
    constraint: Option<&JoinConstraint>,
) -> impl Iterator<Item = String> + '_ {
    match constraint {
        Some(JoinConstraint::Using(columns) | JoinConstraint::UsingAlias(columns, _)) => {
            columns.as_slice()
        }
        _ => &[],
    }
    .iter()
    .filter_map(object_name_ident)
    .map(ident_key)
}
