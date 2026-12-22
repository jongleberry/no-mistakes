use super::apply::{self, Exec};
use super::helpers::{self, Bind};
use super::index::Executions;
use super::origin::{Built, Root};
use super::scope::{self, Handle};
use crate::prepared::rust_sql::{bindings::Bindings, resolve};
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Expr, ExprAwait, Lit};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Query {
    pub starts: Vec<(u32, bool)>,
    pub binds: Vec<Option<String>>,
    // A single known start can still compete with an unrecognized builder.
    pub unknown_alternative: bool,
    pub weakened_by_ordering_only: bool,
}

impl Query {
    pub(super) fn all_ordering_only(&self) -> bool {
        self.starts.iter().all(|&(_, ord_only)| ord_only)
    }
}

fn single(start: u32, binds: Vec<Option<String>>, ordering_only: bool) -> Query {
    Query {
        starts: vec![(start, ordering_only)],
        binds,
        unknown_alternative: false,
        weakened_by_ordering_only: false,
    }
}

pub(super) fn origins(
    bindings: &Bindings,
    locals: &[Bindings],
    scopes: &[BTreeMap<String, Handle>],
    helpers: &BTreeMap<String, helpers::Returned>,
    chain: &Built<'_>,
) -> Option<Query> {
    match &chain.root {
        Root::Sql { start, path } if resolved(bindings, locals, path, true) => {
            Some(single(*start, idents(scopes, &chain.binds), chain.cloned))
        }
        Root::Sql { .. } => None,
        Root::Call { start, path, args } => {
            if resolved(bindings, locals, path, false) {
                return Some(single(*start, idents(scopes, &chain.binds), chain.cloned));
            }
            let key = path.get_ident()?.unraw().to_string();
            if locals.iter().any(|scope| scope.shadows(&key))
                || scope::lookup(scopes, &key).is_some()
            {
                return None;
            }
            let returned = helpers.get(&key)?;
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
            Some(single(
                returned.start,
                binds,
                chain.cloned || returned.ordering_only,
            ))
        }
        Root::Local(name) => match scope::lookup(scopes, &name.unraw().to_string()) {
            Some(Handle::Query(mut query)) => {
                if chain.cloned {
                    for (_, ord_only) in &mut query.starts {
                        *ord_only = true;
                    }
                }
                query.binds.extend(idents(scopes, &chain.binds));
                Some(query)
            }
            _ => None,
        },
    }
}

pub(super) fn record(
    calls: &mut Executions<'_>,
    start: u32,
    binds: Vec<Option<String>>,
    waited: &ExprAwait,
    function: u32,
    (unconditional, single_origin, ordering_only, discarded): (bool, bool, bool, bool),
    exec: Exec,
) {
    let Some((index, call)) = calls.lookup(start) else {
        return;
    };
    let range = waited.span().byte_range();
    let await_span = (range.start as u32, range.end as u32);
    if !discarded {
        if !call.await_ranges.contains(&await_span) {
            call.await_ranges.push(await_span);
        }
        if !single_origin {
            call.execution_escaped = true;
        }
    }
    if ordering_only {
        return;
    }
    if let Exec::Ambiguous { ids } = &exec {
        call.candidate_transactions.extend_from_slice(ids);
    }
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
    if (range.start as u32) > start {
        call.execution_range = await_span;
    }
    match exec {
        Exec::Local { id, line } => {
            call.transaction_id = Some(id);
            call.transaction_line = Some(line);
            call.executor_transaction_known = true;
            calls.track(id, index);
        }
        Exec::Borrowed { id } => {
            call.caller_transaction_id = Some(id);
            calls.track(id, index);
        }
        Exec::Ambiguous { .. } => {
            call.forget_transaction();
            call.caller_transaction_id = None;
        }
        Exec::Unknown => {}
    }
}

fn resolved(bindings: &Bindings, locals: &[Bindings], path: &syn::Path, is_macro: bool) -> bool {
    resolve(bindings, locals, path, is_macro).is_some_and(|name| helpers::known_sql(&name))
}

fn idents(scopes: &[BTreeMap<String, Handle>], binds: &[Option<&Expr>]) -> Vec<Option<String>> {
    binds
        .iter()
        .map(|bind| bind.and_then(|expr| apply::identity(scopes, expr)))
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
