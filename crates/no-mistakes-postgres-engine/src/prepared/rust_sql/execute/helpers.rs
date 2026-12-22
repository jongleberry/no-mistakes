use super::origin::{self, built};
use crate::prepared::rust_sql::{bindings::Bindings, function_name, macros, resolve};
use std::collections::BTreeMap;
use syn::{Block, Expr, FnArg, Item, ItemFn, Pat, Signature, Stmt};

#[derive(Clone)]
pub(super) struct Returned {
    pub start: u32,
    pub binds: Vec<Bind>,
    pub text: Option<super::text::Text>,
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
    let params = parameters(signature);
    let mut scopes = vec![params
        .iter()
        .map(|(index, name)| {
            (
                name.clone(),
                super::scope::Handle::Input {
                    id: *index as u32,
                    index: *index,
                    name: name.clone(),
                },
            )
        })
        .collect()];
    for statement in prefix {
        evaluate(&mut scopes, statement);
    }
    let (start, text) = match &built.root {
        origin::Root::Sql {
            start,
            path,
            invocation,
        } if resolve(bindings, locals, path, true).is_some_and(|name| known_sql(&name)) => {
            let name = resolve(bindings, locals, path, true)?;
            let sql = macros::argument(&name, invocation).and_then(|sql| sql)?;
            let text = super::text::expression(&scopes, &sql);
            (*start, Some(text))
        }
        origin::Root::Call { start, path, args }
            if resolve(bindings, locals, path, false).is_some_and(|name| known_sql(&name)) =>
        {
            let text = args
                .first()
                .map(|expr| super::text::expression(&scopes, expr));
            (*start, text)
        }
        _ => return None,
    };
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
                .find_map(|(index, parameter)| (parameter == &name).then_some(Bind::Param(*index)))
                .unwrap_or(Bind::Fixed(None)),
            _ => Bind::Fixed(None),
        })
        .collect();
    Some(Returned { start, binds, text })
}

pub(super) fn known_sql(name: &str) -> bool {
    function_name(name)
        || matches!(
            name,
            "query_unchecked" | "query_as_unchecked" | "query_scalar_unchecked"
        )
}

fn parameters(signature: &Signature) -> Vec<(usize, String)> {
    let mut position = 0usize;
    signature
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(pat) => {
                let index = position;
                position += 1;
                pat_name(&pat.pat).map(|name| (index, name))
            }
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

/// Statements before the returned query count for its SQL text exactly as they
/// already do for its binds. A plain reassignment takes its new value, a
/// rebinding through a match over literals takes those values, and anything
/// else that writes a name makes that name opaque.
fn evaluate(scopes: &mut [BTreeMap<String, super::scope::Handle>], statement: &Stmt) {
    match statement {
        Stmt::Local(local) => {
            let Some(name) = super::scope::pat_ident(&local.pat) else {
                return invalidate(scopes, statement);
            };
            let Some(init) = &local.init else {
                return invalidate(scopes, statement);
            };
            let name = name.to_string();
            super::scope::insert(scopes, &name, text_handle(scopes, &init.expr));
        }
        Stmt::Expr(Expr::Assign(assign), _) => {
            let Some(name) = path_ident(&assign.left) else {
                return invalidate(scopes, statement);
            };
            let handle = text_handle(scopes, &assign.right);
            super::scope::replace(scopes, &name, handle);
        }
        _ => invalidate(scopes, statement),
    }
}

fn text_handle(
    scopes: &[BTreeMap<String, super::scope::Handle>],
    expr: &Expr,
) -> super::scope::Handle {
    if let Some(name) = path_ident(expr) {
        if let Some(handle) = super::scope::lookup(scopes, &name) {
            return handle;
        }
    }
    if let Some(text) = super::text::composition(scopes, expr) {
        return super::scope::Handle::Text(text);
    }
    super::scope::Handle::Unknown
}

fn invalidate(scopes: &mut [BTreeMap<String, super::scope::Handle>], statement: &Stmt) {
    let mut names = super::mutations::Names::default();
    names.preceding(statement);
    for name in names.iter() {
        super::scope::insert(scopes, &name.to_string(), super::scope::Handle::Unknown);
    }
}
