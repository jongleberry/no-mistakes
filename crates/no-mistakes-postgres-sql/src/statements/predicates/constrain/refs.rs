use super::Ctx;
use crate::idents::{unwrap_expr, visit_child_exprs};
use sqlparser::ast::{Expr, Ident};
use std::collections::BTreeSet;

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

pub(super) fn collect_unqualified_identifiers(
    expr: &Expr,
    positions: Option<&[(u32, u32)]>,
    out: &mut BTreeSet<String>,
) {
    let expr = unwrap_expr(expr);
    if let Expr::Identifier(ident) = expr {
        if !is_placeholder(ident, positions) {
            out.insert(crate::idents::ident_key(ident));
        }
        return;
    }
    visit_child_exprs(expr, &mut |child| {
        collect_unqualified_identifiers(child, positions, out);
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
                other.alias.is_none() && ctx.projection.qualifier_matches(&other.table, qualifier)
            })
            .count()
            == 1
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
        Expr::CompoundIdentifier(parts) => qualifier_and_column(parts)
            .is_some_and(|(qualifier, _)| qualifier_matches(&qualifier, ctx)),
        _ => false,
    }
}
