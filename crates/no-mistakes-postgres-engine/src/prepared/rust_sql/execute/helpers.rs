use super::origin::{self, built};
use crate::prepared::rust_sql::{bindings::Bindings, function_name, resolve};
use std::collections::BTreeMap;
use syn::{Block, Expr, FnArg, Item, ItemFn, Pat, Signature, Stmt};

#[derive(Clone)]
pub(super) struct Returned {
    pub start: u32,
    pub binds: Vec<Bind>,
}

#[derive(Clone)]
pub(super) enum Bind {
    Param(usize),
    Fixed(Option<String>),
}

pub(super) fn collect(items: &[Item]) -> BTreeMap<String, Returned> {
    let mut helpers = BTreeMap::new();
    walk(items, &Bindings::collect(items), &[], &mut helpers);
    helpers
}

fn walk(
    items: &[Item],
    bindings: &Bindings,
    locals: &[Bindings],
    helpers: &mut BTreeMap<String, Returned>,
) {
    for item in items {
        if let Item::Fn(item) = item {
            note(item, bindings, locals, helpers);
        }
    }
}

fn note(
    item: &ItemFn,
    bindings: &Bindings,
    locals: &[Bindings],
    helpers: &mut BTreeMap<String, Returned>,
) {
    let Some(returned) = returned_query(&item.sig, &item.block, bindings, locals) else {
        return;
    };
    helpers.insert(item.sig.ident.to_string(), returned);
}

fn returned_query(
    signature: &Signature,
    block: &Block,
    bindings: &Bindings,
    locals: &[Bindings],
) -> Option<Returned> {
    let (tail, prefix) = block.stmts.split_last()?;
    let expr = match tail {
        Stmt::Expr(expr, None) => expr,
        _ => return None,
    };
    let built = built(expr)?;
    let start = match &built.root {
        origin::Root::Sql { start, path }
            if resolve(bindings, locals, path, true).is_some_and(|name| known_sql(&name)) =>
        {
            *start
        }
        origin::Root::Call { start, path, .. }
            if resolve(bindings, locals, path, false).is_some_and(|name| known_sql(&name)) =>
        {
            *start
        }
        _ => return None,
    };
    let params = parameters(signature);
    let mut invalidated = super::mutations::Names::default();
    let prelude_drop =
        !bindings.shadows("drop") && !Bindings::function(signature, block).shadows("drop");
    for statement in prefix {
        if prelude_drop && super::deferred::drops_future(statement) {
            continue;
        }
        invalidated.preceding(statement);
    }
    let binds = built
        .binds
        .into_iter()
        .map(|bind| match bind.and_then(path_ident) {
            Some(name) if !invalidated.contains(&name) => params
                .iter()
                .position(|parameter| parameter == &name)
                .map(Bind::Param)
                .unwrap_or(Bind::Fixed(None)),
            _ => Bind::Fixed(None),
        })
        .collect();
    Some(Returned { start, binds })
}

pub(super) fn known_sql(name: &str) -> bool {
    function_name(name)
        || matches!(
            name,
            "query_unchecked" | "query_as_unchecked" | "query_scalar_unchecked"
        )
}

fn parameters(signature: &Signature) -> Vec<String> {
    signature
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(pat) => pat_name(&pat.pat),
            FnArg::Receiver(_) => None,
        })
        .collect()
}

fn pat_name(pattern: &Pat) -> Option<String> {
    match pattern {
        Pat::Ident(name) => Some(name.ident.to_string()),
        Pat::Type(inner) => pat_name(&inner.pat),
        _ => None,
    }
}

fn path_ident(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(path) => path.path.get_ident().map(|ident| ident.to_string()),
        Expr::Paren(inner) => path_ident(&inner.expr),
        _ => None,
    }
}
