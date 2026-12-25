use super::helpers::{known_sql, pat_name, Bind};
use super::origin::{self, built};
use crate::prepared::rust_sql::{bindings::Bindings, resolve};
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::visit::Visit;
use syn::{Expr, Stmt};

pub(super) fn step_prefix_stmt(
    statement: &Stmt,
    ctx: (&Bindings, &[Bindings], &[String]),
    invalidated: &mut super::mutations::Names,
    local_queries: &mut BTreeMap<String, (u32, Vec<Bind>)>,
) {
    let binding = match statement {
        Stmt::Local(local) => pat_name(&local.pat).zip(
            local
                .init
                .as_ref()
                .filter(|init| init.diverge.is_none())
                .map(|i| &*i.expr),
        ),
        Stmt::Expr(Expr::Assign(assign), _) => {
            super::scope::moved_name(&assign.left).map(|n| (n, &*assign.right))
        }
        _ => None,
    };
    if let Some((name, rhs)) = binding {
        let mut expr_mutations = super::mutations::Names::default();
        expr_mutations.visit_expr(rhs);
        local_queries.retain(|key, _| !expr_mutations.contains(key));
        invalidated.visit_expr(rhs);
        match resolve_chain(rhs, ctx, invalidated, local_queries) {
            Some((start, binds, _)) => {
                local_queries.insert(name, (start, binds));
            }
            None => {
                local_queries.remove(&name);
            }
        }
        invalidated.preceding(statement);
        return;
    }
    let mut mutated = super::mutations::Names::default();
    mutated.preceding(statement);
    local_queries.retain(|key, _| !mutated.contains(key));
    invalidated.preceding(statement);
}

pub(super) fn resolve_chain(
    expr: &Expr,
    (bindings, locals, params): (&Bindings, &[Bindings], &[String]),
    invalidated: &super::mutations::Names,
    local_queries: &BTreeMap<String, (u32, Vec<Bind>)>,
) -> Option<(u32, Vec<Bind>, bool)> {
    let built = built(expr)?;
    let (start, mut binds, local_root) = match &built.root {
        origin::Root::Sql { start, path, .. }
            if resolve(bindings, locals, path, true).is_some_and(|name| known_sql(&name)) =>
        {
            (*start, Vec::new(), false)
        }
        origin::Root::Call { start, path, .. }
            if resolve(bindings, locals, path, false).is_some_and(|name| known_sql(&name)) =>
        {
            (*start, Vec::new(), false)
        }
        origin::Root::Local(name) => {
            let (start, binds) = local_queries.get(&name.unraw().to_string())?.clone();
            (start, binds, true)
        }
        _ => return None,
    };
    binds.extend(built.binds.into_iter().map(|bind| {
        match bind.and_then(super::scope::moved_name) {
            Some(name) if !invalidated.contains(&name) => params
                .iter()
                .position(|parameter| parameter == &name)
                .map_or(Bind::Fixed(None), Bind::Param),
            _ => Bind::Fixed(None),
        }
    }));
    Some((start, binds, built.cloned || local_root))
}
