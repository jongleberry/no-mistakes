//! Lowering of Python calls on a named receiver.
use super::super::model::{push_binding_fallback, BindingKind, CallIr, StmtIr};
use super::with_stmt::resolve_fallback_ext;
use super::PyCtx;

pub(super) type PyCallArgs = (Vec<Option<String>>, Vec<(String, Option<String>)>);

pub(super) fn extract_attr_call(
    (recv, method): (String, String),
    (line, awaited): (usize, bool),
    (target, kind): (Option<String>, BindingKind),
    (arg_names, kw_args): PyCallArgs,
    ctx: &PyCtx,
    out: &mut Vec<StmtIr>,
) -> bool {
    let callee = format!("{recv}.{method}");
    let ext = ctx.external_for_module(&recv);
    if !ext.is_empty() {
        out.push(StmtIr::Call(CallIr {
            line,
            callee,
            local_name: None,
            external_modules: ext,
            arg_names,
            kw_args,
        }));
        return false;
    }
    if method == "getconn" || (method == "acquire" && awaited) {
        out.push(StmtIr::Acquire {
            line,
            callee,
            pool: recv,
            binding: target,
            scoped_to_block: false,
            requires_pool_release: method == "getconn",
            requires_await_release: method == "getconn" && awaited,
        });
        return true;
    }
    if method == "putconn" || (method == "release" && awaited) {
        let handle = arg_names.first().and_then(Option::as_deref).or_else(|| {
            kw_args
                .iter()
                .find(|(k, _)| matches!(k.as_str(), "conn" | "connection"))
                .and_then(|(_, v)| v.as_deref())
        });
        if let Some(h) = handle {
            out.push(StmtIr::Release {
                handle: h.to_owned(),
                pool: Some(recv),
                awaited,
            });
        }
        return true;
    }
    if method == "close" {
        if awaited {
            out.push(StmtIr::Release {
                handle: recv,
                pool: None,
                awaited: true,
            });
        }
        return true;
    }
    if matches!(
        method.as_str(),
        "fetch" | "fetchrow" | "fetchval" | "execute" | "executemany"
    ) {
        let sym_ext = ctx.external_for_symbol(&recv);
        if !sym_ext.is_empty() {
            out.push(StmtIr::Call(CallIr {
                line,
                callee: callee.clone(),
                local_name: None,
                external_modules: sym_ext,
                arg_names,
                kw_args,
            }));
        }
        out.push(StmtIr::PoolQuery {
            line,
            callee,
            pool: recv,
        });
        return false;
    }
    out.push(StmtIr::Call(CallIr {
        line,
        callee,
        local_name: None,
        external_modules: resolve_fallback_ext(&recv, ctx),
        arg_names,
        kw_args,
    }));
    if method == "cursor" && kind == BindingKind::Unknown {
        push_binding_fallback(target, BindingKind::NonPool, out);
        return true;
    }
    false
}
