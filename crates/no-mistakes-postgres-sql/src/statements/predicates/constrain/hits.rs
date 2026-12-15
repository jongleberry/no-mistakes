use super::super::outputs::{bare_binding, BareBinding};
use super::{refs, unwrap_expr, Cols, Ctx, Expr, MAX_DEFERRED_CLAUSES};
use std::collections::BTreeSet;

pub(super) fn absorb(
    cols: &mut Cols,
    predicate: &Expr,
    column: &Expr,
    other: &Expr,
    ctx: &Ctx<'_, impl super::super::Projection>,
) {
    if refs::references(other, ctx) {
        return;
    }
    record_hit(
        cols,
        predicate,
        Some(other),
        &[other],
        column_hit(column, ctx),
        ctx,
    );
}

fn record_hit(
    cols: &mut Cols,
    predicate: &Expr,
    other: Option<&Expr>,
    rhs_exprs: &[&Expr],
    hit: Option<Hit>,
    ctx: &Ctx<'_, impl super::super::Projection>,
) {
    let Some(name) = project_hit(predicate, other, hit, ctx) else {
        return;
    };
    if name.row_dependent
        || rhs_exprs
            .iter()
            .any(|expr| refs::row_dependent_references(expr, ctx))
    {
        cols.uncertain_unqualified.insert(name.column);
        return;
    }
    if !name.all_base {
        cols.uncertain_unqualified.insert(name.column);
        return;
    }
    let mut rhs_idents = BTreeSet::new();
    for expr in rhs_exprs {
        refs::collect_deferred_identifiers(expr, ctx, &mut rhs_idents);
    }
    if let Some(peers) = name.join_peers {
        if !cols.proven.contains(&name.column) {
            let clauses = cols.join_scoped.entry(name.column).or_default();
            if clauses.len() < MAX_DEFERRED_CLAUSES {
                clauses.insert((peers, rhs_idents));
            }
        }
    } else if rhs_idents.is_empty() {
        if name.proven {
            cols.pending.remove(&name.column);
            cols.deferred.remove(&name.column);
            cols.join_scoped.remove(&name.column);
            cols.proven.insert(name.column);
        } else if !cols.proven.contains(&name.column) {
            cols.pending.insert(name.column);
        }
    } else if !cols.proven.contains(&name.column) {
        let clauses = cols.deferred.entry(name.column).or_default();
        if clauses.len() < MAX_DEFERRED_CLAUSES {
            clauses.insert((name.proven, rhs_idents));
        }
    }
}

pub(super) struct Hit {
    column: String,
    proven: bool,
    all_base: bool,
    join_peers: Option<Vec<usize>>,
    pub(super) row_dependent: bool,
}

pub(super) fn column_hit(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> Option<Hit> {
    match unwrap_expr(expr) {
        Expr::Identifier(ident)
            if ctx.positions.is_some_and(|positions| {
                super::super::super::value::is_placeholder_ident_at(ident, Some(positions))
            }) =>
        {
            None
        }
        Expr::Identifier(ident) => {
            let column = crate::idents::ident_key(ident);
            let binding = if ctx.top_selection {
                bare_binding(ctx.outputs, &column, ctx.index)
            } else {
                BareBinding::Unknown
            };
            if matches!(binding, BareBinding::Other) {
                return None;
            }
            let current = matches!(binding, BareBinding::Current);
            Some(Hit {
                column,
                proven: ctx.from_items <= 1 || current,
                all_base: ctx.all_base || current,
                join_peers: None,
                row_dependent: false,
            })
        }
        Expr::CompoundIdentifier(parts) => {
            let (qualifier, column) = refs::qualifier_and_column(parts)?;
            if refs::qualifier_matches(&qualifier, ctx) {
                Some(Hit {
                    column,
                    proven: true,
                    all_base: true,
                    join_peers: None,
                    row_dependent: false,
                })
            } else if refs::join_alias_matches(&qualifier, ctx) {
                let unique = refs::unique_join_alias(ctx);
                let merged = ctx.instances[ctx.index]
                    .using_merged_peers
                    .get(&column)
                    .filter(|peers| peers.contains(&ctx.index));
                let join_peers = (!unique && ctx.join_all_base).then(|| {
                    ctx.join_members
                        .iter()
                        .copied()
                        .filter(|&member| {
                            member != ctx.index
                                && merged.is_none_or(|peers| !peers.contains(&member))
                        })
                        .collect()
                });
                Some(Hit {
                    column,
                    proven: unique,
                    all_base: ctx.join_all_base,
                    join_peers,
                    row_dependent: false,
                })
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn from_hit(
    predicate: &Expr,
    other: Option<&Expr>,
    rhs_exprs: &[&Expr],
    hit: Option<Hit>,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> Cols {
    let mut cols = Cols::default();
    record_hit(&mut cols, predicate, other, rhs_exprs, hit, ctx);
    cols
}

fn project_hit(
    predicate: &Expr,
    other: Option<&Expr>,
    hit: Option<Hit>,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> Option<Hit> {
    let hit = hit?;
    let peers = ctx
        .instances
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != ctx.index)
        .map(|(_, instance)| instance.table.as_str());
    let (column, proven) = ctx.projection.map(
        predicate,
        other,
        &ctx.instances[ctx.index].table,
        hit.column,
        hit.proven,
        peers,
    )?;
    Some(Hit {
        column,
        proven,
        all_base: hit.all_base,
        join_peers: hit.join_peers,
        row_dependent: hit.row_dependent,
    })
}

pub(super) fn null_test(hit: Option<Hit>) -> Cols {
    let mut cols = Cols::default();
    let column = hit.filter(|h| h.proven).map(|h| h.column);
    cols.null_columns.extend(column);
    cols
}
