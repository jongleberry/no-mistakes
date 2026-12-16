use super::Instance;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{BinaryOperator, Expr, JoinConstraint, JoinOperator};

pub(in super::super) fn record<'a>(
    instances: &mut [Instance<'a>],
    start: usize,
    right: usize,
    op: &'a JoinOperator,
    projection: &impl super::super::Projection,
) {
    if let JoinOperator::Join(JoinConstraint::On(on))
    | JoinOperator::Inner(JoinConstraint::On(on)) = op
    {
        collect(&mut instances[start..], right - start, on, projection);
    }
}

// Only conjuncts are guaranteed. Never lift a pair through OR or NOT.
fn collect<'a>(
    sources: &mut [Instance<'a>],
    split: usize,
    expr: &'a Expr,
    projection: &impl super::super::Projection,
) {
    let Expr::BinaryOp { left, op, right } = unwrap_expr(expr) else {
        return;
    };
    match op {
        BinaryOperator::And => {
            collect(sources, split, left, projection);
            collect(sources, split, right, projection);
        }
        BinaryOperator::Eq => {
            if let (Some(lhs), Some(rhs)) = (row(left), row(right)) {
                if lhs.len() == rhs.len() {
                    for (a, b) in lhs.iter().zip(rhs) {
                        pair(sources, split, expr, a, b, projection);
                    }
                }
            }
        }
        _ => {}
    }
}

fn pair<'a>(
    sources: &mut [Instance<'a>],
    split: usize,
    expr: &'a Expr,
    a: &'a Expr,
    b: &'a Expr,
    projection: &impl super::super::Projection,
) {
    let (Some((i, left)), Some((j, right))) =
        (owner(projection, sources, a), owner(projection, sources, b))
    else {
        return;
    };
    if left == right && (i < split) != (j < split) {
        sources[i].row_pairs.push((expr, a, b));
        sources[j].row_pairs.push((expr, b, a));
    }
}

fn owner(
    projection: &impl super::super::Projection,
    sources: &[Instance<'_>],
    expr: &Expr,
) -> Option<(usize, String)> {
    let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
        return None;
    };
    let [qualifier, column] = parts.as_slice() else {
        return None;
    };
    let name = ident_key(qualifier);
    let mut matches = sources.iter().enumerate().filter(|(_, source)| {
        !source.outer_alias_hidden
            && source.alias.as_deref().map_or_else(
                || projection.qualifier_matches(&source.table, &name),
                |alias| alias == name,
            )
    });
    let (index, _) = matches.next()?;
    matches.next().is_none().then(|| (index, ident_key(column)))
}

fn row(expr: &Expr) -> Option<Vec<&Expr>> {
    use sqlparser::ast::{FunctionArg, FunctionArgExpr, FunctionArguments};
    match unwrap_expr(expr) {
        Expr::Tuple(values) => Some(values.iter().collect()),
        Expr::Function(f)
            if f.name.to_string().eq_ignore_ascii_case("row")
                && f.over.is_none()
                && f.filter.is_none()
                && f.within_group.is_empty() =>
        {
            let FunctionArguments::List(args) = &f.args else {
                return None;
            };
            if args.duplicate_treatment.is_some() || !args.clauses.is_empty() {
                return None;
            }
            args.args
                .iter()
                .map(|arg| match arg {
                    FunctionArg::Unnamed(FunctionArgExpr::Expr(value)) => Some(value),
                    _ => None,
                })
                .collect()
        }
        _ => None,
    }
}
