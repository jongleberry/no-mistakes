//! Statements before the returned query count for its SQL text exactly as they
//! already do for its binds. A plain reassignment takes its new value, a
//! rebinding through a match over literals takes those values, and anything
//! else that writes a name makes that name opaque.

use super::helpers::path_ident;
use std::collections::BTreeMap;
use syn::{Expr, Stmt};

pub(super) fn evaluate(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    statement: &Stmt,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) {
    match statement {
        Stmt::Local(local) => {
            let Some(name) = super::scope::pat_ident(&local.pat) else {
                return invalidate(scopes, statement);
            };
            let Some(init) = &local.init else {
                return invalidate(scopes, statement);
            };
            let name = name.to_string();
            super::scope::insert(
                scopes,
                &name,
                text_handle(scopes, &init.expr, bindings, locals),
            );
        }
        Stmt::Expr(Expr::Assign(assign), _) => {
            let Some(name) = path_ident(&assign.left) else {
                return invalidate(scopes, statement);
            };
            let handle = text_handle(scopes, &assign.right, bindings, locals);
            super::scope::replace(scopes, &name, handle);
        }
        _ => invalidate(scopes, statement),
    }
}

fn text_handle(
    scopes: &[BTreeMap<String, super::scope::Handle>],
    expr: &Expr,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> super::scope::Handle {
    if let Some(name) = path_ident(expr) {
        if let Some(handle) = super::scope::lookup(scopes, &name) {
            return handle;
        }
    }
    if let Some(text) = super::text::composition(scopes, expr, bindings, locals) {
        return super::scope::Handle::Text {
            id: Some(super::origin::byte_start(expr)),
            text,
        };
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
