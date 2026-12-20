//! Keep checkout identities separate from their movable local bindings.
use std::collections::{BTreeMap, BTreeSet};
use syn::{spanned::Spanned, Expr, FnArg, Item, ItemFn, Pat, Stmt, Type};

#[derive(Clone)]
pub(crate) struct Site {
    pub line: usize,
    pub callee: String,
    pub external: Option<String>,
}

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
        Expr::Reference(r) => name(&r.expr),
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

fn pools(f: &ItemFn, imports: &BTreeSet<String>) -> BTreeMap<String, usize> {
    let mut result = BTreeMap::new();
    for (i, arg) in f.sig.inputs.iter().enumerate() {
        let FnArg::Typed(arg) = arg else { continue };
        let Pat::Ident(id) = &*arg.pat else { continue };
        let ty = match &*arg.ty {
            Type::Reference(r) => &*r.elem,
            ty => ty,
        };
        if let Type::Path(p) = ty {
            let parts = p.path.segments.iter().map(|s| s.ident.to_string());
            if parts.clone().eq(["sqlx", "PgPool"])
                || parts.eq(["sqlx", "postgres", "PgPool"])
                || p.path
                    .get_ident()
                    .is_some_and(|id| imports.contains(&id.to_string()))
            {
                result.insert(id.ident.to_string(), i);
            }
        }
    }
    result
}

fn statement(stmt: &Stmt) -> Option<(Option<String>, &Expr)> {
    match stmt {
        Stmt::Expr(expr, _) => Some((None, expr)),
        Stmt::Local(local) => {
            let Pat::Ident(id) = &local.pat else {
                return None;
            };
            Some((Some(id.ident.to_string()), &local.init.as_ref()?.expr))
        }
        _ => None,
    }
}

pub(super) fn collect(file: &syn::File) -> Vec<Site> {
    let imports = imports::pool_names(file);
    let functions = file.items.iter().filter_map(|item| match item {
        Item::Fn(f) => Some(f),
        _ => None,
    });
    let mut helpers = BTreeMap::new();
    for f in functions.clone() {
        let params = pools(f, &imports);
        if let Some(index) = f
            .block
            .stmts
            .first()
            .and_then(statement)
            .and_then(|(_, e)| acquire(e))
            .and_then(|p| params.get(&p))
        {
            helpers.insert(f.sig.ident.to_string(), *index);
        }
    }
    let mut sites = Vec::new();
    for f in functions {
        let mut params = pools(f, &imports);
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
            let pool = acquire(e).and_then(|p| params.get(&p).copied());
            if !held.is_empty() {
                if let Some(base) = awaited(e) {
                    if let Some(site) = classify(
                        base,
                        pool,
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
                params.remove(&b);
                aliases.remove(&b);
                handles.remove(&b);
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
use classify::classify;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
