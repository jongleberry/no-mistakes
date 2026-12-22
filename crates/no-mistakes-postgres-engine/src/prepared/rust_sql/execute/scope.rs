use super::helpers;
use super::input_type::InputType;
use super::origin::{self, built};
use crate::prepared::rust_sql::resolve;
use std::collections::BTreeMap;
mod pattern;
pub(super) use pattern::{bind_pattern, let_patterns, with_pattern};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Expr, Ident, Type};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Handle {
    Pool,
    Connection,
    Transaction {
        id: u32,
        line: u32,
        borrowed: bool,
    },
    /// More than one transaction can reach this name, so it proves none of them.
    Ambiguous {
        ids: Vec<u32>,
    },
    Closed,
    Query(super::prove::Query),
    Builder(super::builder::Builder),
    Text {
        /// `None` when a join saw two different identities or an opaque side:
        /// the text alternatives stay, but no binding identity can be proven.
        id: Option<u32>,
        text: super::text::Text,
    },
    Input {
        id: u32,
        index: usize,
        name: String,
        ty: InputType,
    },
    Value {
        id: u32,
    },
    /// The slot is occupied, so lookup does not revive an outer binding.
    Unknown,
}

pub(super) fn transaction_ids(handle: &Handle) -> Vec<u32> {
    match handle {
        Handle::Transaction { id, .. } => vec![*id],
        Handle::Ambiguous { ids } => ids.clone(),
        _ => Vec::new(),
    }
}

pub(super) fn lookup(scopes: &[BTreeMap<String, Handle>], name: &str) -> Option<Handle> {
    scopes
        .iter()
        .rev()
        .find_map(|scope| scope.get(name).cloned())
}

pub(super) fn insert(scopes: &mut [BTreeMap<String, Handle>], name: &str, handle: Handle) {
    if let Some(scope) = scopes.last_mut() {
        scope.insert(name.to_string(), handle);
    }
}

pub(super) fn replace(scopes: &mut [BTreeMap<String, Handle>], name: &str, handle: Handle) {
    for scope in scopes.iter_mut().rev() {
        if let Some(slot) = scope.get_mut(name) {
            *slot = handle;
            return;
        }
    }
    insert(scopes, name, handle);
}

/// Every name a pattern binds becomes an opaque value in the scope where it
/// is visible: the pattern creates a new binding, so a use inside never
/// resolves to an outer same-named parameter.
pub(super) fn close_name(scopes: &mut [BTreeMap<String, Handle>], name: &str) {
    for scope in scopes.iter_mut().rev() {
        if let Some(slot) = scope.get_mut(name) {
            if matches!(slot, Handle::Transaction { .. }) {
                *slot = Handle::Closed;
            }
            return;
        }
    }
}

pub(super) fn close_id(scopes: &mut [BTreeMap<String, Handle>], id: u32) {
    for scope in scopes {
        for handle in scope.values_mut() {
            if let Handle::Transaction { id: current, .. } = handle {
                if *current == id {
                    *handle = Handle::Closed;
                }
            }
        }
    }
}

pub(super) fn type_handle(
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
    ty: &Type,
    id: u32,
    line: u32,
) -> Handle {
    let ty = super::place::peel_type(ty);
    let Type::Path(path) = ty else {
        return Handle::Value { id };
    };
    match resolve(bindings, locals, &path.path, false).as_deref() {
        Some("Transaction") => Handle::Transaction {
            id,
            line,
            borrowed: true,
        },
        Some("PgPool" | "Pool") => Handle::Pool,
        Some("PgConnection" | "PoolConnection") => Handle::Connection,
        _ => Handle::Value { id },
    }
}

pub(super) fn classify(
    scopes: &[BTreeMap<String, Handle>],
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
    helpers: &BTreeMap<String, helpers::Returned>,
    expr: &Expr,
) -> Handle {
    let peeled = super::place::peel_try(expr);
    if let Expr::Await(waited) = peeled {
        let base = super::place::peel_try(&waited.base);
        if let Expr::MethodCall(call) = base {
            if call.method == "begin" && begins_transaction(scopes, &call.receiver) {
                return Handle::Transaction {
                    id: origin::byte_start(call),
                    line: call.span().start().line as u32,
                    borrowed: false,
                };
            }
        }
        return Handle::Value {
            id: origin::byte_start(peeled),
        };
    }
    match super::place::peel_place(peeled) {
        super::place::Place::Name(name) => {
            lookup(scopes, &name.unraw().to_string()).unwrap_or(Handle::Value {
                id: origin::byte_start(peeled),
            })
        }
        super::place::Place::Reborrow(inner) => classify(scopes, bindings, locals, helpers, inner),
        super::place::Place::Other => {
            if let Some(builder) = super::builder::new(bindings, locals, scopes, peeled) {
                return Handle::Builder(builder);
            }
            if let Some(chain) = built(peeled) {
                if let Some(handle) =
                    super::prove::origins(bindings, locals, scopes, helpers, &chain)
                {
                    return Handle::Query(handle);
                }
            }
            if let Some((id, text)) = super::text::composition(scopes, peeled, bindings, locals) {
                return Handle::Text {
                    id: id.or(Some(origin::byte_start(peeled))),
                    text,
                };
            }
            Handle::Value {
                id: origin::byte_start(peeled),
            }
        }
    }
}

pub(super) fn begins_transaction(scopes: &[BTreeMap<String, Handle>], receiver: &Expr) -> bool {
    matches!(
        place_handle(scopes, receiver),
        Some(Handle::Pool | Handle::Connection | Handle::Transaction { .. })
    )
}

pub(super) fn place_handle(scopes: &[BTreeMap<String, Handle>], expr: &Expr) -> Option<Handle> {
    match super::place::peel_place(super::place::peel_try(expr)) {
        super::place::Place::Name(name) => lookup(scopes, &name.unraw().to_string()),
        super::place::Place::Reborrow(inner) => place_handle(scopes, inner),
        super::place::Place::Other => None,
    }
}

pub(super) fn moved_name(expr: &Expr) -> Option<String> {
    match super::place::peel_paren(expr) {
        Expr::Path(path) => path.path.get_ident().map(|ident| ident.unraw().to_string()),
        _ => None,
    }
}

pub(super) fn pat_ident(pattern: &syn::Pat) -> Option<&Ident> {
    match pattern {
        syn::Pat::Ident(name) => Some(&name.ident),
        syn::Pat::Type(inner) => pat_ident(&inner.pat),
        syn::Pat::Reference(inner) => pat_ident(&inner.pat),
        syn::Pat::Paren(inner) => pat_ident(&inner.pat),
        _ => None,
    }
}
