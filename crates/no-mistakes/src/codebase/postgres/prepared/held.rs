//! Keep checkout identities separate from their movable local bindings.
use std::collections::{BTreeMap, BTreeSet};

mod body;
mod receiver;
mod units;
use syn::{Expr, Item, Pat, Stmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SiteKind {
    HeldPoolQuery,
    External {
        module: String,
        passes_held_pool: bool,
    },
    UnresolvedHelper,
    UnresolvedPool,
    UnresolvedIdentity,
    UnresolvedOwner,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    pub line: usize,
    pub callee: String,
    pub kind: SiteKind,
}

fn unparen(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(p) = expr {
        expr = &p.expr;
    }
    expr
}

fn owned(expr: &Expr) -> Option<String> {
    let Expr::Path(p) = unparen(expr) else {
        return None;
    };
    p.path.get_ident().map(ToString::to_string)
}

fn name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(p) => Some(p.path.get_ident()?.to_string()),
        Expr::Paren(p) => name(&p.expr),
        Expr::Reference(r) => name(&r.expr),
        Expr::MethodCall(m) if m.method == "clone" && m.args.is_empty() => name(&m.receiver),
        _ => None,
    }
}

fn awaited(expr: &Expr) -> Option<&Expr> {
    match unparen(expr) {
        Expr::Try(t) => awaited(&t.expr),
        Expr::Await(a) => Some(unparen(&a.base)),
        _ => None,
    }
}

fn acquire(expr: &Expr) -> Option<String> {
    let Expr::MethodCall(m) = awaited(expr)? else {
        return None;
    };
    if m.method != "acquire" || !m.args.is_empty() {
        return None;
    }
    name(&m.receiver)
}

mod imports;
mod origins;

fn statement(stmt: &Stmt) -> Option<(Option<String>, &Expr)> {
    match stmt {
        Stmt::Expr(Expr::Assign(a), _) => Some((owned(&a.left), &a.right)),
        Stmt::Expr(expr, _) => Some((None, expr)),
        Stmt::Local(local) => {
            let pat = match &local.pat {
                Pat::Type(p) => &*p.pat,
                other => other,
            };
            let binding = match pat {
                Pat::Ident(id) => Some(id.ident.to_string()),
                _ => None,
            };
            Some((binding, &local.init.as_ref()?.expr))
        }
        _ => None,
    }
}

pub(super) fn collect(file: &syn::File) -> Vec<Site> {
    let mut sites = Vec::new();
    units::module(&file.items, &origins::Origins::new(&file.items), &mut sites);
    sites
}

mod classify;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
