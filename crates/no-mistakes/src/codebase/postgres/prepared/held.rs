//! Keep checkout identities separate from their movable local bindings.
use std::collections::{BTreeMap, BTreeSet};
use syn::{spanned::Spanned, Expr, Item, ItemFn, Pat, Stmt};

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

use classify::{classify, local_helpers};

fn owned(expr: &Expr) -> Option<String> {
    let Expr::Path(p) = expr else { return None };
    p.path.get_ident().map(ToString::to_string)
}

fn dropped_owner(expr: &Expr) -> Option<String> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = &*call.func else {
        return None;
    };
    let parts = path.path.segments.iter().map(|s| s.ident.to_string());
    if path.path.is_ident("drop")
        || parts.clone().eq(["mem", "drop"])
        || parts.eq(["std", "mem", "drop"])
    {
        return owned(call.args.first()?);
    }
    None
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
    match expr {
        Expr::Try(t) => awaited(&t.expr),
        Expr::Await(a) => Some(&a.base),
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
use imports::pools;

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
    let origins = origins::Origins::new(file);
    let functions = file.items.iter().filter_map(|item| match item {
        Item::Fn(f) => Some(f),
        _ => None,
    });
    let helpers = local_helpers(functions.clone(), &origins);
    let mut sites = Vec::new();
    for f in functions {
        let mut origins = origins.scoped(f);
        let mut params = pools(f, &origins.pools);
        let mut unknown = origins.unknown_params(f);
        let mut aliases = helpers.clone();
        let mut handles = BTreeMap::new();
        let mut held = BTreeMap::new();
        for (id, stmt) in f.block.stmts.iter().enumerate() {
            let Some((binding, e)) = statement(stmt) else {
                continue;
            };
            let returning = matches!(e, Expr::Return(_));
            let e = match e {
                Expr::Return(ret) => {
                    let Some(value) = ret.expr.as_deref() else {
                        break;
                    };
                    value
                }
                _ => e,
            };
            if let Some(key) = dropped_owner(e).and_then(|n| handles.remove(&n)) {
                held.remove(&key);
            }
            let receiver = acquire(e);
            if let Some(p) = receiver.as_ref().filter(|p| unknown.contains(*p)) {
                sites.push(Site {
                    line: e.span().start().line,
                    callee: p.clone(),
                    kind: SiteKind::UnresolvedPool,
                });
            }
            let pool = receiver.and_then(|p| params.get(&p).copied());
            if !held.is_empty() {
                if let Some(base) = awaited(e) {
                    if let Some(site) = classify(
                        base,
                        pool,
                        f.sig.inputs.len(),
                        &aliases,
                        &params,
                        &held.values().copied().collect(),
                    ) {
                        sites.push(site);
                    }
                }
            }
            if returning {
                break;
            }
            if let Some(b) = binding {
                let source = name(e);
                let moved = owned(e).and_then(|n| handles.remove(&n));
                let helper = source.as_ref().and_then(|n| aliases.get(n)).copied();
                origins.rebind(
                    &b,
                    stmt,
                    e,
                    f.sig.inputs.len() + id,
                    &mut params,
                    &mut unknown,
                );
                aliases.remove(&b);
                // Assignment drops the old value after evaluating the RHS. Shadowing keeps it alive.
                if let Some(old) = handles.remove(&b) {
                    if matches!(stmt, Stmt::Expr(Expr::Assign(_), _)) {
                        if classify::takes_owner(e, &b) {
                            sites.push(Site {
                                line: e.span().start().line,
                                callee: b.clone(),
                                kind: SiteKind::UnresolvedOwner,
                            });
                        }
                        held.remove(&old);
                    }
                }
                if let Some(pool) = pool {
                    held.insert(id, pool);
                    handles.insert(b, id);
                } else if let Some(key) = moved {
                    handles.insert(b, key);
                } else if let Some(index) = helper {
                    aliases.insert(b, index);
                }
            }
        }
    }
    sites
}

mod classify;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
