use super::{name, BTreeMap, BTreeSet, Expr, Site, SiteKind};
use syn::visit::Visit;
use syn::{spanned::Spanned, ItemFn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LocalHelper {
    Acquires(usize),
    Safe,
}

struct HasAwaitOrMacro(bool);

impl<'ast> Visit<'ast> for HasAwaitOrMacro {
    fn visit_expr_await(&mut self, _: &'ast syn::ExprAwait) {
        self.0 = true;
    }

    fn visit_macro(&mut self, _: &'ast syn::Macro) {
        self.0 = true;
    }
}

pub(super) fn is_safe_local_helper(f: &ItemFn) -> bool {
    if f.sig.asyncness.is_none() {
        return false;
    }
    let mut visitor = HasAwaitOrMacro(false);
    visitor.visit_block(&f.block);
    !visitor.0
}

fn passes_held_pool(
    call: &syn::ExprCall,
    params: &BTreeMap<String, usize>,
    held: &BTreeSet<usize>,
) -> bool {
    call.args
        .iter()
        .filter_map(name)
        .filter_map(|arg| params.get(&arg))
        .any(|pool| held.contains(pool))
}

fn classify_local(
    line: usize,
    callee: String,
    helper: &str,
    call: &syn::ExprCall,
    helpers: &BTreeMap<String, LocalHelper>,
    params: &BTreeMap<String, usize>,
    held: &BTreeSet<usize>,
) -> Option<Site> {
    match helpers.get(helper) {
        Some(LocalHelper::Acquires(index)) => {
            let pool = name(call.args.get(*index)?)?;
            held.contains(params.get(&pool)?).then_some(Site {
                line,
                callee,
                kind: SiteKind::HeldPoolQuery,
            })
        }
        Some(LocalHelper::Safe) => None,
        None => passes_held_pool(call, params, held).then_some(Site {
            line,
            callee,
            kind: SiteKind::UnresolvedHelper,
        }),
    }
}

pub(super) fn classify(
    base: &Expr,
    pool: Option<usize>,
    parameter_count: usize,
    helpers: &BTreeMap<String, LocalHelper>,
    params: &BTreeMap<String, usize>,
    held: &BTreeSet<usize>,
) -> Option<Site> {
    let line = base.span().start().line;
    if let Some(id) = pool {
        // Only distinct parameters are assumed independent. Fresh local IDs
        // identify bindings, but two factories can return the same pool.
        let kind = if held.contains(&id) {
            SiteKind::HeldPoolQuery
        } else if id >= parameter_count || held.iter().any(|p| *p >= parameter_count) {
            SiteKind::UnresolvedIdentity
        } else {
            return None;
        };
        return Some(Site {
            line,
            callee: "acquire".into(),
            kind,
        });
    }
    let Expr::Call(call) = base else { return None };
    let Expr::Path(path) = &*call.func else {
        return None;
    };
    let parts: Vec<_> = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    match parts.as_slice() {
        [first, helper] if first == "self" => classify_local(
            line,
            format!("self::{helper}"),
            helper,
            call,
            helpers,
            params,
            held,
        ),
        [module, method] => Some(Site {
            line,
            callee: format!("{module}::{method}"),
            kind: SiteKind::External {
                module: module.clone(),
                passes_held_pool: passes_held_pool(call, params, held),
            },
        }),
        [helper] => classify_local(line, helper.clone(), helper, call, helpers, params, held),
        _ if !parts.is_empty() && passes_held_pool(call, params, held) => Some(Site {
            line,
            callee: parts.join("::"),
            kind: SiteKind::UnresolvedHelper,
        }),
        _ => None,
    }
}

use super::{acquire, imports::pools, origins, statement};

pub(super) fn local_helpers<'a>(
    functions: impl Iterator<Item = &'a ItemFn>,
    origins: &origins::Origins,
) -> BTreeMap<String, LocalHelper> {
    let mut helpers = BTreeMap::new();
    for f in functions {
        let params = pools(&f.sig, &origins.pools);
        if let Some(index) = f
            .block
            .stmts
            .first()
            .and_then(statement)
            .and_then(|(_, e)| acquire(e))
            .and_then(|p| params.get(&p))
        {
            helpers.insert(f.sig.ident.to_string(), LocalHelper::Acquires(*index));
        } else if is_safe_local_helper(f) {
            helpers.insert(f.sig.ident.to_string(), LocalHelper::Safe);
        }
    }
    helpers
}

pub(super) fn takes_owner(expr: &Expr, binding: &str) -> bool {
    let args = match super::unparen(expr) {
        Expr::Try(t) => return takes_owner(&t.expr, binding),
        Expr::Await(a) => return takes_owner(&a.base, binding),
        Expr::Call(c) => &c.args,
        Expr::MethodCall(m) if super::owned(&m.receiver).as_deref() == Some(binding) => {
            return true
        }
        Expr::MethodCall(m) => &m.args,
        _ => return false,
    };
    args.iter()
        .any(|arg| super::owned(arg).as_deref() == Some(binding))
}

pub(super) fn dropped_owner(expr: &Expr) -> Option<String> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = &*call.func else {
        return None;
    };
    let parts = path.path.segments.iter().map(|s| s.ident.to_string());
    if path.path.is_ident("drop")
        || parts.clone().eq(["mem", "drop"])
        || parts.eq(["std", "mem", "drop"])
    {
        return super::owned(call.args.first()?);
    }
    None
}
