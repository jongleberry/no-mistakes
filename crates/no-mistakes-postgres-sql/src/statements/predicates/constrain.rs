mod refs;
mod sets;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

use crate::idents::unwrap_expr;
use sqlparser::ast::{BinaryOperator, Expr, InTarget};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAX_DEFERRED_CLAUSES: usize = 8;
pub(super) type DeferredComparison = (String, bool, Vec<String>);
pub(super) struct ProjectedColumns {
    pub constrained: Vec<String>,
    pub unqualified: Vec<String>,
    pub pending_comparisons: Vec<DeferredComparison>,
    pub uncertain_unqualified: Vec<String>,
}

pub(super) struct Instance<'a> {
    pub table: String,
    pub alias: Option<String>,
    pub column_aliases: Vec<String>,
    pub joined: bool,
    pub line: usize,
    pub extra_on: Vec<&'a Expr>,
    pub on: Option<&'a Expr>,
}

#[derive(Default)]
struct Cols {
    proven: BTreeSet<String>,
    pending: BTreeSet<String>,
    deferred: BTreeMap<String, BTreeSet<(bool, BTreeSet<String>)>>,
    uncertain_unqualified: BTreeSet<String>,
}

struct Ctx<'a, P> {
    instances: &'a [Instance<'a>],
    index: usize,
    from_items: usize,
    all_base: bool,
    positions: Option<&'a [(u32, u32)]>,
    projection: &'a P,
}

pub(super) fn constrain_projected(
    instances: &[Instance<'_>],
    selection: Option<&Expr>,
    from_items: usize,
    all_base: bool,
    positions: super::super::value::PlaceholderPositions<'_>,
    projection: &impl super::Projection,
) -> Vec<ProjectedColumns> {
    instances
        .iter()
        .enumerate()
        .map(|(index, instance)| {
            let ctx = Ctx {
                instances,
                index,
                from_items,
                all_base,
                positions,
                projection,
            };
            let mut cols = Cols::default();
            if instance.joined {
                if let Some(on) = instance.on {
                    cols = sets::union(cols, columns_from_expr(on, &ctx));
                }
            }
            for on in &instance.extra_on {
                cols = sets::union(cols, columns_from_expr(on, &ctx));
            }
            if let Some(selection) = selection {
                cols = sets::union(cols, columns_from_expr(selection, &ctx));
            }
            let pending_comparisons = cols
                .deferred
                .into_iter()
                .flat_map(|(column, clauses)| {
                    clauses.into_iter().map(move |(qualified, idents)| {
                        (column.clone(), qualified, idents.into_iter().collect())
                    })
                })
                .collect();
            ProjectedColumns {
                constrained: cols.proven.into_iter().collect(),
                unqualified: cols.pending.into_iter().collect(),
                pending_comparisons,
                uncertain_unqualified: cols.uncertain_unqualified.into_iter().collect(),
            }
        })
        .collect()
}

fn columns_from_expr(predicate: &Expr, ctx: &Ctx<'_, impl super::Projection>) -> Cols {
    match unwrap_expr(predicate) {
        Expr::BinaryOp { left, op, right } => match op {
            BinaryOperator::And => {
                sets::union(columns_from_expr(left, ctx), columns_from_expr(right, ctx))
            }
            BinaryOperator::Or => {
                sets::intersect(columns_from_expr(left, ctx), columns_from_expr(right, ctx))
            }
            BinaryOperator::Eq
            | BinaryOperator::Gt
            | BinaryOperator::Lt
            | BinaryOperator::GtEq
            | BinaryOperator::LtEq => compare(predicate, left, right, ctx),
            _ => Cols::default(),
        },
        Expr::Between {
            expr,
            negated: false,
            low,
            high,
        } if !refs::references(low, ctx) && !refs::references(high, ctx) => from_hit(
            predicate,
            None,
            &[low.as_ref(), high.as_ref()],
            column_hit(expr, ctx),
            ctx,
        ),
        Expr::In {
            expr,
            target: InTarget::List(list),
            negated: false,
            ..
        } if !list.iter().any(|item| refs::references(item, ctx)) => {
            let refs: Vec<&Expr> = list.iter().collect();
            from_hit(predicate, None, &refs, column_hit(expr, ctx), ctx)
        }
        Expr::In {
            expr,
            target: InTarget::Subquery(_),
            negated: false,
            ..
        } => from_hit(predicate, None, &[], column_hit(expr, ctx), ctx),
        Expr::AnyOp {
            left,
            compare_op: BinaryOperator::Eq,
            right,
            ..
        } if !refs::references(right, ctx) => from_hit(
            predicate,
            Some(right),
            &[right.as_ref()],
            column_hit(left, ctx),
            ctx,
        ),
        _ => Cols::default(),
    }
}

fn compare(
    predicate: &Expr,
    left: &Expr,
    right: &Expr,
    ctx: &Ctx<'_, impl super::Projection>,
) -> Cols {
    let mut cols = Cols::default();
    absorb(&mut cols, predicate, left, right, ctx);
    absorb(&mut cols, predicate, right, left, ctx);
    cols
}

mod hits;
use hits::{absorb, column_hit, from_hit};
