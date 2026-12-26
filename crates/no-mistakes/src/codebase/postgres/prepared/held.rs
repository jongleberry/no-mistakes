//! Keep checkout identities separate from their movable local bindings.
use std::collections::{BTreeMap, BTreeSet};
use syn::{spanned::Spanned, Expr, Pat, Stmt};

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Acquisition {
    Binding(String),
    Unknown(String),
    Other,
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

mod classify;
mod functions;
mod helpers;
mod imports;
mod origins;
mod scan;
use imports::pools;
use origins::Origins;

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
    let collected = functions::collect(file);
    let mut prepared: Vec<(Origins, BTreeMap<String, helpers::LocalHelper>)> = Vec::new();
    for module in &collected.modules {
        let parent = if module.inherits_parent {
            module.parent.map(|index| &prepared[index].0)
        } else {
            None
        };
        let origins = parent.map_or_else(
            || Origins::new(module.items),
            |parent| Origins::inherited(module.items, parent),
        );
        let helpers = helpers::local_helpers(module, &origins);
        prepared.push((origins, helpers));
    }
    let mut sites = Vec::new();
    for scoped in &collected.functions {
        let (origins, helpers) = &prepared[scoped.module];
        scan::scan(scoped.function, origins, helpers, &mut sites);
    }
    sites
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
