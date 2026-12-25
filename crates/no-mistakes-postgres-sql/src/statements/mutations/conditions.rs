use crate::idents::{ident_key, unwrap_expr};
use crate::SqlRelationPredicateFact;
use sqlparser::ast::{BinaryOperator, Expr, Ident, JoinConstraint, JoinOperator, TableWithJoins};
use std::collections::BTreeMap;

/// Column name, and whether it was qualified with the relation.
type Conditions = BTreeMap<String, bool>;

/// The columns of `relation` that the WHERE clause, and for a FROM or USING
/// relation each inner JOIN condition, restrict. The write target cannot be
/// named in those JOIN conditions.
pub(super) fn conditioned(
    relation: &SqlRelationPredicateFact,
    target: bool,
    selection: Option<&Expr>,
    tables: &[TableWithJoins],
) -> Vec<(String, bool)> {
    let joins = tables
        .iter()
        .flat_map(|table| &table.joins)
        .filter(|_| !target)
        .filter_map(|join| match &join.join_operator {
            JoinOperator::Join(JoinConstraint::On(on))
            | JoinOperator::Inner(JoinConstraint::On(on)) => Some(on),
            _ => None,
        });
    selection
        .into_iter()
        .chain(joins)
        .fold(Conditions::new(), |all, expr| {
            union(all, of(expr, relation))
        })
        .into_iter()
        .collect()
}

fn union(mut left: Conditions, right: Conditions) -> Conditions {
    for (column, qualified) in right {
        *left.entry(column).or_default() |= qualified;
    }
    left
}

fn of(expr: &Expr, relation: &SqlRelationPredicateFact) -> Conditions {
    let columns = |exprs: &[&Expr]| {
        exprs
            .iter()
            .filter_map(|expr| column(expr, relation))
            .fold(Conditions::new(), |all, (name, qualified)| {
                union(all, Conditions::from([(name, qualified)]))
            })
    };
    match unwrap_expr(expr) {
        Expr::BinaryOp { left, op, right } => match op {
            BinaryOperator::And => union(of(left, relation), of(right, relation)),
            BinaryOperator::Or => {
                let other = of(right, relation);
                of(left, relation)
                    .into_iter()
                    .filter_map(|(name, qualified)| {
                        let other = *other.get(&name)?;
                        Some((name, qualified && other))
                    })
                    .collect()
            }
            BinaryOperator::Eq
            | BinaryOperator::NotEq
            | BinaryOperator::Lt
            | BinaryOperator::Gt
            | BinaryOperator::LtEq
            | BinaryOperator::GtEq => columns(&[left, right]),
            _ => Conditions::new(),
        },
        Expr::Between {
            expr,
            negated: false,
            ..
        }
        | Expr::In {
            expr,
            negated: false,
            ..
        } => columns(&[expr]),
        Expr::AnyOp {
            left,
            compare_op: BinaryOperator::Eq,
            ..
        } => columns(&[left]),
        Expr::IsNull(value) | Expr::IsNotNull(value) => columns(&[value]),
        _ => Conditions::new(),
    }
}

/// A column that can belong to `relation`: bare, or qualified with it.
pub(super) fn column(expr: &Expr, relation: &SqlRelationPredicateFact) -> Option<(String, bool)> {
    match unwrap_expr(expr) {
        Expr::Identifier(name) => Some((ident_key(name), false)),
        Expr::CompoundIdentifier(parts) => {
            let (name, qualifier) = parts.split_last()?;
            names(qualifier, relation).then(|| (ident_key(name), true))
        }
        _ => None,
    }
}

fn names(qualifier: &[Ident], relation: &SqlRelationPredicateFact) -> bool {
    let parts: Vec<_> = qualifier.iter().map(ident_key).collect();
    if let Some(alias) = &relation.alias {
        return parts == [alias.as_str()];
    }
    let table = relation.table.as_str();
    match parts.as_slice() {
        [name] => table.rsplit('.').next() == Some(name),
        [schema, name] => {
            table == format!("{schema}.{name}") || (schema == "public" && table == name)
        }
        _ => false,
    }
}
