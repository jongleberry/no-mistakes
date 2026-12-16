mod hits;
mod nulls;
mod refs;
mod sets;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
mod types;
use crate::idents::unwrap_expr;
use hits::{absorb, column_hit, from_hit};
use sqlparser::ast::{BinaryOperator, Expr, InTarget};
use types::{collect_pending, Cols, Ctx, MAX_DEFERRED_CLAUSES};
pub(super) use types::{ExtraOn, Instance, ProjectedColumns};

pub(super) fn constrain_projected(
    instances: &[Instance<'_>],
    selection: Option<&Expr>,
    from_items: usize,
    all_base: bool,
    outputs: &super::outputs::FromOutputs,
    positions: super::super::value::PlaceholderPositions<'_>,
    projection: &impl super::Projection,
) -> Vec<ProjectedColumns> {
    instances
        .iter()
        .enumerate()
        .map(|(index, instance)| {
            let inner_ctx = Ctx {
                instances,
                index,
                from_items,
                all_base,
                outputs,
                top_selection: false,
                positions,
                projection,
                outer_scope: false,
                alias_hidden: false,
                join_alias: None,
                join_members: &[],
                join_all_base: all_base,
                join_has_column_aliases: false,
            };
            let outer_ctx = Ctx {
                outer_scope: true,
                top_selection: true,
                alias_hidden: instance.outer_alias_hidden,
                join_alias: instance.outer_join_alias.as_deref(),
                join_members: &instance.outer_join_members,
                join_all_base: instance.outer_join_all_base,
                join_has_column_aliases: instance.outer_join_has_column_aliases,
                ..inner_ctx
            };
            let mut cols = Cols::default();
            let mut inner_scope = None;
            for on in &instance.local_on {
                cols = sets::union(cols, columns_from_expr(on, &inner_ctx));
            }
            for &(predicate, column, peer) in &instance.row_pairs {
                absorb(&mut cols, predicate, column, peer, &inner_ctx);
            }
            if instance.outer_join_column_aliases.is_some() {
                let mut local = std::mem::take(&mut cols);
                cols.null_columns = std::mem::take(&mut local.null_columns);
                inner_scope = build_inner_scope(local);
            }
            for extra in instance.visible_clauses() {
                let extra_ctx = Ctx {
                    outer_scope: true,
                    alias_hidden: extra.alias_hidden,
                    join_alias: extra.join_alias.as_deref(),
                    join_members: &extra.join_members,
                    join_all_base: extra.join_all_base,
                    join_has_column_aliases: extra.join_has_column_aliases,
                    ..inner_ctx
                };
                cols = sets::union(cols, columns_from_expr(extra.expr, &extra_ctx));
            }
            if let Some(selection) = selection {
                cols = sets::union(cols, columns_from_expr(selection, &outer_ctx));
            }
            let join_scoped_columns = cols
                .join_scoped
                .into_iter()
                .flat_map(|(column, clauses)| {
                    clauses.into_iter().map(move |(peers, idents)| {
                        (column.clone(), peers, idents.into_iter().collect())
                    })
                })
                .collect();
            ProjectedColumns {
                null_columns: cols.null_columns.into_iter().collect(),
                constrained: cols.proven.into_iter().collect(),
                unqualified: cols.pending.into_iter().collect(),
                pending_comparisons: collect_pending(cols.deferred),
                join_scoped_columns,
                inner_scope,
                uncertain_unqualified: cols.uncertain_unqualified.into_iter().collect(),
            }
        })
        .collect()
}

fn build_inner_scope(cols: Cols) -> Option<Box<crate::SqlInnerScopePredicateFact>> {
    if cols.proven.is_empty()
        && cols.pending.is_empty()
        && cols.deferred.is_empty()
        && cols.uncertain_unqualified.is_empty()
    {
        return None;
    }
    Some(Box::new(crate::SqlInnerScopePredicateFact {
        constrained_columns: cols.proven.into_iter().collect(),
        unqualified_columns: cols.pending.into_iter().collect(),
        pending_comparisons: collect_pending(cols.deferred),
        uncertain_unqualified_columns: cols.uncertain_unqualified.into_iter().collect(),
    }))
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
        Expr::Exists {
            subquery,
            negated: false,
        } => nulls::exists(subquery, ctx),
        Expr::IsNull(expr) => nulls::test(expr, ctx),
        Expr::Value(value) => nulls::literal(&value.value),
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
            target: InTarget::Subquery(query),
            negated: false,
            ..
        } => {
            let hit = column_hit(expr, ctx).map(|mut hit| {
                hit.row_dependent = refs::row_dependent_query(query, ctx);
                hit
            });
            from_hit(predicate, None, &[], hit, ctx)
        }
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
