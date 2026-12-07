use super::*;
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
    if !name.all_base {
        cols.uncertain_unqualified.insert(name.column);
        return;
    }
    let mut rhs_idents = BTreeSet::new();
    for expr in rhs_exprs {
        refs::collect_unqualified_identifiers(expr, ctx.positions, &mut rhs_idents);
    }
    if rhs_idents.is_empty() {
        if name.proven {
            cols.pending.remove(&name.column);
            cols.deferred.remove(&name.column);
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
            Some(Hit {
                column,
                proven: ctx.from_items <= 1,
                all_base: ctx.all_base,
            })
        }
        Expr::CompoundIdentifier(parts) => {
            let (qualifier, column) = refs::qualifier_and_column(parts)?;
            refs::qualifier_matches(&qualifier, ctx).then_some(Hit {
                column,
                proven: true,
                all_base: true,
            })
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
    })
}
