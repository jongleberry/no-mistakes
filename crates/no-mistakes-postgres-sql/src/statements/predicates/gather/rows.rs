use super::Instance;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{BinaryOperator, Expr, JoinConstraint, JoinOperator};

pub(in super::super) fn record<'a>(
    instances: &mut [Instance<'a>],
    start: usize,
    right: usize,
    op: &'a JoinOperator,
) {
    if let JoinOperator::Join(JoinConstraint::On(on))
    | JoinOperator::Inner(JoinConstraint::On(on)) = op
    {
        collect(&mut instances[start..], right - start, on);
    }
}

// Only conjuncts are guaranteed. Never lift a pair through OR or NOT.
fn collect<'a>(sources: &mut [Instance<'a>], split: usize, expr: &'a Expr) {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(expr) else {
        return;
    };
    match op {
        BinaryOperator::And => {
            collect(sources, split, left);
            collect(sources, split, right);
        }
        BinaryOperator::Eq => {
            if let (Expr::Tuple(lhs), Expr::Tuple(rhs)) = (unwrap_expr(left), unwrap_expr(right)) {
                if lhs.len() == rhs.len() {
                    for (a, b) in lhs.iter().zip(rhs) {
                        pair(sources, split, expr, a, b);
                    }
                }
            }
        }
        _ => {}
    }
}

fn pair<'a>(sources: &mut [Instance<'a>], split: usize, expr: &'a Expr, a: &'a Expr, b: &'a Expr) {
    let (Some((i, left)), Some((j, right))) = (owner(sources, a), owner(sources, b)) else {
        return;
    };
    if left == right && (i < split) != (j < split) {
        sources[i].row_pairs.push((expr, a, b));
        sources[j].row_pairs.push((expr, b, a));
    }
}

fn owner(sources: &[Instance<'_>], expr: &Expr) -> Option<(usize, String)> {
    let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
        return None;
    };
    let [qualifier, column] = parts.as_slice() else {
        return None;
    };
    let name = ident_key(qualifier);
    let mut matches = sources.iter().enumerate().filter(|(_, source)| {
        !source.outer_alias_hidden && source.alias.as_deref().unwrap_or(&source.table) == name
    });
    let (index, _) = matches.next()?;
    matches.next().is_none().then(|| (index, ident_key(column)))
}
