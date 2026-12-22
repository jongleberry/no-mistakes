use super::helpers;
use super::index::Executions;
use super::origin;
use super::scope::{self, Handle};
use crate::prepared::rust_sql::bindings::Bindings;
use std::collections::BTreeMap;
use syn::{Expr, ExprAwait};

#[derive(Clone)]
pub(super) enum Exec {
    Local { id: u32, line: u32 },
    Borrowed { id: u32 },
    Ambiguous { ids: Vec<u32> },
    Unknown,
}

#[expect(clippy::too_many_arguments, reason = "shared visitor state")]
pub(super) fn note_await(
    scopes: &[BTreeMap<String, Handle>],
    bindings: &Bindings,
    locals: &[Bindings],
    helpers: &BTreeMap<String, helpers::Returned>,
    calls: &mut Executions<'_>,
    function: u32,
    unconditional: bool,
    waited: &ExprAwait,
) {
    let Expr::MethodCall(call) = super::prove::origin_base(&waited.base) else {
        return;
    };
    let call = match call.method.to_string().as_str() {
        "fetch_one" | "fetch_optional" | "fetch_all" | "execute" => call,
        "next" | "try_next" if call.args.is_empty() => {
            let Expr::MethodCall(stream) = super::prove::origin_base(&call.receiver) else {
                return;
            };
            if stream.method != "fetch" {
                return;
            }
            stream
        }
        _ => return,
    };
    let Some(chain) = origin::built(&call.receiver) else {
        return;
    };
    let Some(found) = super::prove::origins(bindings, locals, scopes, helpers, &chain) else {
        return;
    };
    let unconditional = unconditional && !found.unknown_alternative && found.starts.len() == 1;
    let exec = call
        .args
        .first()
        .map(|arg| executor(scopes, arg))
        .unwrap_or(Exec::Unknown);
    for start in &found.starts {
        super::prove::record(
            calls,
            *start,
            super::prove::Shape {
                binds: found.binds.clone(),
                text: found.texts.get(start).map(Vec::as_slice),
                generated: found.generated.get(start).copied(),
                callee: found.callees.get(start).cloned().flatten(),
            },
            waited,
            function,
            unconditional,
            exec.clone(),
        );
    }
}

pub(super) fn executor(scopes: &[BTreeMap<String, Handle>], expr: &Expr) -> Exec {
    match scope::place_handle(scopes, expr) {
        Some(Handle::Transaction {
            id,
            line,
            borrowed: false,
        }) => Exec::Local { id, line },
        Some(Handle::Transaction {
            id, borrowed: true, ..
        }) => Exec::Borrowed { id },
        Some(Handle::Ambiguous { ids }) => Exec::Ambiguous { ids },
        _ => Exec::Unknown,
    }
}

pub(super) fn identity(scopes: &[BTreeMap<String, Handle>], expr: &Expr) -> Option<String> {
    if let Some(handle) = scope::place_handle(scopes, expr) {
        return match handle {
            Handle::Value { id } | Handle::Input { id, .. } | Handle::Transaction { id, .. } => {
                Some(format!("binding:{id}"))
            }
            Handle::Text { id, .. } => id.map(|id| format!("binding:{id}")),
            _ => None,
        };
    }
    super::prove::literal(expr)
}
