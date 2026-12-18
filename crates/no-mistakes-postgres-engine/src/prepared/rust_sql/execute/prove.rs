use super::apply::{self, Exec};
use super::helpers::{self, Bind};
use super::origin::{Built, Root};
use super::scope::{self, Handle};
use crate::prepared::rust_sql::{bindings::Bindings, resolve};
use crate::EmbeddedSqlCall;
use std::collections::BTreeMap;
use syn::spanned::Spanned;
use syn::{Expr, ExprAwait, Lit};

pub(super) fn origins(
    bindings: &Bindings,
    locals: &[Bindings],
    scopes: &[BTreeMap<String, Handle>],
    helpers: &BTreeMap<String, helpers::Returned>,
    chain: &Built<'_>,
) -> Vec<(u32, Vec<Option<String>>)> {
    match &chain.root {
        Root::Sql { start, path } if resolved(bindings, locals, path, true) => {
            vec![(*start, idents(scopes, &chain.binds))]
        }
        Root::Sql { .. } => Vec::new(),
        Root::Call { start, path, args } => {
            if resolved(bindings, locals, path, false) {
                return vec![(*start, idents(scopes, &chain.binds))];
            }
            let Some(name) = path.get_ident() else {
                return Vec::new();
            };
            if locals.iter().any(|scope| scope.shadows(&name.to_string()))
                || scope::lookup(scopes, &name.to_string()).is_some()
            {
                return Vec::new();
            }
            let Some(returned) = helpers.get(&name.to_string()) else {
                return Vec::new();
            };
            let mut binds = returned
                .binds
                .iter()
                .map(|bind| match bind {
                    Bind::Param(index) => args
                        .iter()
                        .nth(*index)
                        .and_then(|arg| apply::identity(scopes, arg)),
                    Bind::Fixed(value) => value.clone(),
                })
                .collect::<Vec<_>>();
            binds.extend(idents(scopes, &chain.binds));
            vec![(returned.start, binds)]
        }
        Root::Local(name) => match scope::lookup(scopes, &name.to_string()) {
            Some(Handle::Query { start, mut binds }) => {
                binds.extend(idents(scopes, &chain.binds));
                vec![(start, binds)]
            }
            Some(Handle::Queries { starts, mut binds }) => {
                binds.extend(idents(scopes, &chain.binds));
                starts
                    .into_iter()
                    .map(|start| (start, binds.clone()))
                    .collect()
            }
            _ => Vec::new(),
        },
    }
}

#[expect(clippy::too_many_arguments, reason = "one recorded execution")]
pub(super) fn record(
    calls: &mut [EmbeddedSqlCall],
    starts: &[u32],
    start: u32,
    binds: Vec<Option<String>>,
    waited: &ExprAwait,
    function: u32,
    unconditional: bool,
    exec: Exec,
) {
    let Some(index) = starts.iter().position(|origin| *origin == start) else {
        return;
    };
    let call = &mut calls[index];
    if call.execution_awaited {
        // A second await of the same origin is still an execution. Drop the single
        // transaction proof instead of toggling the annotation obligation off.
        call.forget_transaction();
        call.caller_transaction_id = None;
        call.execution_unconditional = false;
        call.bound_parameters.clear();
        return;
    }
    call.execution_awaited = true;
    call.execution_unconditional = unconditional && !matches!(exec, Exec::Ambiguous { .. });
    call.execution_scope = function;
    call.bound_parameters = binds;
    let range = waited.span().byte_range();
    if (range.start as u32) > start {
        call.execution_range = (range.start as u32, range.end as u32);
    }
    let ambiguous = match exec {
        Exec::Local { id, line } => {
            call.transaction_id = Some(id);
            call.transaction_line = Some(line);
            call.executor_transaction_known = true;
            None
        }
        Exec::Borrowed { id } => {
            call.caller_transaction_id = Some(id);
            None
        }
        Exec::Ambiguous { ids } => {
            call.forget_transaction();
            call.caller_transaction_id = None;
            Some(ids)
        }
        Exec::Unknown => None,
    };
    if let Some(ids) = ambiguous {
        obscure(calls, &ids);
    }
}

pub(super) fn obscure(calls: &mut [EmbeddedSqlCall], ids: &[u32]) {
    if ids.is_empty() {
        return;
    }
    for call in calls {
        let hit = call.transaction_id.is_some_and(|id| ids.contains(&id))
            || call
                .caller_transaction_id
                .is_some_and(|id| ids.contains(&id));
        if hit {
            call.executor_transaction_known = false;
            call.execution_unconditional = false;
        }
    }
}

fn resolved(bindings: &Bindings, locals: &[Bindings], path: &syn::Path, is_macro: bool) -> bool {
    resolve(bindings, locals, path, is_macro).is_some_and(|name| helpers::known_sql(&name))
}

fn idents(scopes: &[BTreeMap<String, Handle>], binds: &[&Expr]) -> Vec<Option<String>> {
    binds
        .iter()
        .map(|bind| apply::identity(scopes, bind))
        .collect()
}

pub(super) fn origin_base(expr: &Expr) -> &Expr {
    match expr {
        Expr::Try(inner) => origin_base(&inner.expr),
        Expr::Paren(inner) => origin_base(&inner.expr),
        other => other,
    }
}

pub(super) fn literal(expr: &Expr) -> Option<String> {
    let Expr::Lit(literal) = expr else {
        return None;
    };
    let text = match &literal.lit {
        Lit::Str(value) => value.value(),
        Lit::Int(value) => value.base10_digits().to_string(),
        Lit::Bool(value) => value.value.to_string(),
        _ => return None,
    };
    Some(format!("literal:{text}"))
}
