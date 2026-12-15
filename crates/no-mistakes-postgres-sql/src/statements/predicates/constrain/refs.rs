use super::Ctx;
use crate::erased_visit::VisitErased;
use crate::idents::{unwrap_expr, visit_child_exprs};
use sqlparser::ast::{Expr, Ident, Query, Visitor};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) fn references(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> bool {
    let expr = unwrap_expr(expr);
    if node_references(expr, ctx) {
        return true;
    }
    let mut found = false;
    visit_child_exprs(expr, &mut |child| {
        found = found || references(child, ctx);
    });
    found
}

pub(super) fn row_dependent_references(
    expr: &Expr,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> bool {
    row_dependent_scan(expr, ctx)
}

pub(super) fn row_dependent_query(
    query: &Query,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> bool {
    row_dependent_scan(query, ctx)
}

fn row_dependent_scan(
    node: &impl VisitErased,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> bool {
    let check = |expr: &Expr| {
        let expr = unwrap_expr(expr);
        row_dependent_node(expr, ctx)
            || (matches!(expr, Expr::CompoundIdentifier(_)) && node_references(expr, ctx))
    };
    let mut scan = RowDependentScan {
        check: &check,
        found: false,
    };
    let _: ControlFlow<()> = node.visit_erased(&mut scan);
    scan.found
}

struct RowDependentScan<'a> {
    check: &'a dyn Fn(&Expr) -> bool,
    found: bool,
}

impl Visitor for RowDependentScan<'_> {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<Self::Break> {
        if (self.check)(expr) {
            self.found = true;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}

fn row_dependent_node(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> bool {
    match expr {
        Expr::Identifier(ident) if is_placeholder(ident, ctx.positions) => false,
        Expr::Identifier(ident) => {
            let name = crate::idents::ident_key(ident);
            // A bare subquery reference can bind to an outer positional alias.
            // Until local ownership is proven, it cannot certify an independent bound.
            ctx.outputs.row_dependent_bare(&name)
                || ctx.instances[ctx.index].column_aliases.contains(&name)
        }
        Expr::CompoundIdentifier(parts) => qualifier_and_column(parts)
            .is_some_and(|(qualifier, _)| ctx.outputs.row_dependent_qualifier(&qualifier)),
        _ => false,
    }
}

pub(super) fn collect_deferred_identifiers(
    expr: &Expr,
    ctx: &Ctx<'_, impl super::super::Projection>,
    out: &mut BTreeSet<String>,
) {
    let expr = unwrap_expr(expr);
    if let Expr::Identifier(ident) = expr {
        if !is_placeholder(ident, ctx.positions) {
            out.insert(crate::idents::ident_key(ident));
        }
        return;
    }
    if let Expr::CompoundIdentifier(parts) = expr {
        if let Some((qualifier, column)) = qualifier_and_column(parts) {
            if join_alias_matches(&qualifier, ctx) {
                out.insert(column);
            }
        }
        return;
    }
    visit_child_exprs(expr, &mut |child| {
        collect_deferred_identifiers(child, ctx, out);
    });
}

fn is_placeholder(ident: &Ident, positions: Option<&[(u32, u32)]>) -> bool {
    positions.is_some_and(|positions| {
        super::super::super::value::is_placeholder_ident_at(ident, Some(positions))
    })
}

pub(super) fn qualifier_and_column(parts: &[Ident]) -> Option<(String, String)> {
    let column = crate::idents::ident_key(parts.last()?);
    let qualifier = match parts.len() {
        2 => crate::idents::ident_key(&parts[0]),
        3.. => crate::idents::ident_key(&parts[parts.len() - 2]),
        _ => return None,
    };
    Some((qualifier, column))
}

pub(super) fn qualifier_matches(
    qualifier: &str,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> bool {
    let instance = &ctx.instances[ctx.index];
    if ctx.outer_scope && ctx.alias_hidden {
        return false;
    }
    if instance
        .alias
        .as_ref()
        .is_some_and(|alias| alias == qualifier)
    {
        return true;
    }
    instance.alias.is_none()
        && ctx.projection.qualifier_matches(&instance.table, qualifier)
        && ctx
            .instances
            .iter()
            .filter(|other| {
                (!ctx.outer_scope || !other.outer_alias_hidden)
                    && other.alias.is_none()
                    && ctx.projection.qualifier_matches(&other.table, qualifier)
            })
            .count()
            == 1
}

pub(super) fn join_alias_matches(
    qualifier: &str,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> bool {
    ctx.outer_scope && ctx.join_alias == Some(qualifier)
}

pub(super) fn unique_join_alias(ctx: &Ctx<'_, impl super::super::Projection>) -> bool {
    ctx.join_all_base && ctx.join_members.len() == 1 && !ctx.join_has_column_aliases
}

fn node_references(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> bool {
    match expr {
        Expr::Identifier(ident) if is_placeholder(ident, ctx.positions) => false,
        Expr::Identifier(ident) => {
            if ctx.from_items <= 1 {
                return true;
            }
            let key = crate::idents::ident_key(ident);
            ctx.instances[ctx.index]
                .column_aliases
                .iter()
                .any(|alias| alias == &key)
        }
        Expr::CompoundIdentifier(parts) => {
            qualifier_and_column(parts).is_some_and(|(qualifier, column)| {
                qualifier_matches(&qualifier, ctx)
                    || (join_alias_matches(&qualifier, ctx)
                        && (unique_join_alias(ctx)
                            || ctx.instances[ctx.index]
                                .column_aliases
                                .iter()
                                .any(|alias| alias == &column)))
            })
        }
        _ => false,
    }
}
