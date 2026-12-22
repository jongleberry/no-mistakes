use super::scope::{self, Handle};
use super::{helpers, origin, Flow};
use crate::prepared::rust_sql::{callee, resolve};
use syn::ext::IdentExt;
use syn::{Expr, ExprAssign, ExprCall, Local};

pub(super) fn allow_local(flow: &mut Flow<'_>, local: &Local) {
    if flow.dead || flow.probing || scope::pat_ident(&local.pat).is_none() {
        return;
    }
    if let Some(init) = local.init.as_ref().filter(|init| init.diverge.is_none()) {
        if matches!(flow.classified(&init.expr), Handle::Query(_)) {
            origin::allow_chain(&mut flow.allowed, &init.expr);
        }
    }
}

pub(super) fn allow_assign(flow: &mut Flow<'_>, assign: &ExprAssign) {
    if flow.dead || flow.probing {
        return;
    }
    let mut lhs = &*assign.left;
    while let Expr::Paren(inner) = lhs {
        flow.allowed.insert(std::ptr::from_ref(lhs) as usize);
        lhs = &inner.expr;
    }
    if matches!(lhs, Expr::Path(path) if path.path.get_ident().is_some()) {
        flow.allowed.insert(std::ptr::from_ref(lhs) as usize);
        if matches!(flow.classified(&assign.right), Handle::Query(_)) {
            origin::allow_chain(&mut flow.allowed, &assign.right);
        }
    }
}

pub(super) fn allow_drop(flow: &mut Flow<'_>, call: &ExprCall) {
    if flow.dead || flow.probing || call.args.len() != 1 {
        return;
    }
    if matches!(flow.classified(&call.args[0]), Handle::Query(_)) {
        origin::allow_chain(&mut flow.allowed, &call.args[0]);
    }
}

pub(super) fn check_expr(flow: &mut Flow<'_>, expr: &Expr) {
    if flow.dead
        || flow.probing
        || flow.discarded
        || flow.allowed.contains(&(std::ptr::from_ref(expr) as usize))
    {
        return;
    }
    match expr {
        Expr::Path(path) => {
            let Some(ident) = path.path.get_ident() else {
                return;
            };
            let key = ident.unraw().to_string();
            if let Some(Handle::Query(query)) = scope::lookup(&flow.scopes, &key) {
                for &(start, _) in &query.starts {
                    flow.calls.escape(start);
                }
            } else if unshadowed_helper(flow, &key) {
                if let Some(returned) = flow.helpers.get(&key) {
                    flow.calls.escape(returned.start);
                }
            }
        }
        Expr::Call(call) => {
            let Some(path) = callee::path(&call.func) else {
                return;
            };
            if resolve(&flow.bindings, &flow.locals, path, false)
                .is_some_and(|name| helpers::known_sql(&name))
            {
                flow.calls.escape(origin::byte_start(call));
            } else if let Some(ident) = path.get_ident() {
                let key = ident.unraw().to_string();
                if unshadowed_helper(flow, &key) {
                    if let Some(returned) = flow.helpers.get(&key) {
                        flow.calls.escape(returned.start);
                    }
                }
            }
        }
        Expr::Macro(invocation)
            if origin::sql_macro(&invocation.mac)
                && resolve(&flow.bindings, &flow.locals, &invocation.mac.path, true)
                    .is_some_and(|name| helpers::known_sql(&name)) =>
        {
            flow.calls.escape(origin::byte_start(&invocation.mac));
        }
        _ => {}
    }
}

fn unshadowed_helper(flow: &Flow<'_>, key: &str) -> bool {
    !flow.locals.iter().any(|scope| scope.shadows(key))
        && scope::lookup(&flow.scopes, key).is_none()
}
