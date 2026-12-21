//! Python expression and call lowering for held-client analysis.
use super::super::model::{CallIr, StmtIr};
use super::nested::extract_nested_expr;
use super::PyCtx;
use ruff_python_ast::{Expr, ExprCall};
use ruff_text_size::Ranged;

pub(super) fn unwrap_await(mut expr: &Expr) -> &Expr {
    while let Expr::Await(a) = expr {
        expr = &a.value;
    }
    expr
}

pub(super) fn ident_name(expr: &Expr) -> Option<String> {
    let Expr::Name(n) = expr else { return None };
    (n.id.as_str() != "_").then(|| n.id.to_string())
}

pub(super) fn attr_call(call: &ExprCall) -> Option<(String, String)> {
    let Expr::Attribute(a) = &*call.func else {
        return None;
    };
    let recv = ident_name(&a.value)?;
    Some((recv, a.attr.to_string()))
}

pub(super) fn extract_expr(
    expr: &Expr,
    target: Option<String>,
    pool_hint: bool,
    ctx: &PyCtx,
    out: &mut Vec<StmtIr>,
) {
    let awaited = matches!(expr, Expr::Await(_));
    let expr = unwrap_await(expr);
    if let Some(src) = ident_name(expr) {
        if let Some(binding) = target {
            out.push(StmtIr::Copy {
                binding,
                source: src,
            });
        }
        return;
    }
    let Expr::Call(call) = expr else {
        extract_nested_expr(expr, ctx, out);
        emit_fallback(target, pool_hint, out);
        return;
    };
    for arg in &call.arguments.args {
        if ident_name(arg).is_none() {
            extract_expr(arg, None, false, ctx, out);
        }
    }
    for kw in &call.arguments.keywords {
        if ident_name(&kw.value).is_none() {
            extract_expr(&kw.value, None, false, ctx, out);
        }
    }
    let line = ctx.line(call.range().start().to_usize());
    let arg_names: Vec<_> = call.arguments.args.iter().map(ident_name).collect();
    let kw_args: Vec<_> = call
        .arguments
        .keywords
        .iter()
        .filter_map(|kw| {
            let name = kw.arg.as_ref()?.to_string();
            Some((name, ident_name(&kw.value)))
        })
        .collect();
    if let Some((recv, method)) = attr_call(call) {
        if (ctx.pool_mods.contains(&recv) || matches!(recv.as_str(), "psycopg_pool" | "asyncpg"))
            && matches!(
                method.as_str(),
                "ConnectionPool" | "AsyncConnectionPool" | "create_pool"
            )
        {
            if let Some(binding) = target {
                out.push(StmtIr::NewPool { binding });
            }
            return;
        }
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
        } else if matches!(method.as_str(), "getconn" | "acquire") {
            out.push(StmtIr::Acquire {
                line,
                callee,
                pool: recv,
                binding: target,
                scoped_to_block: false,
                requires_pool_release: method == "getconn",
                requires_await_release: method == "getconn" && awaited,
            });
            return;
        } else if method == "putconn" || (method == "release" && awaited) {
            let handle = arg_names.first().and_then(Option::as_deref).or_else(|| {
                kw_args
                    .iter()
                    .find(|(k, _)| matches!(k.as_str(), "conn" | "connection"))
                    .and_then(|(_, v)| v.as_deref())
            });
            if let Some(handle) = handle {
                out.push(StmtIr::Release {
                    handle: handle.to_owned(),
                    pool: Some(recv),
                    awaited,
                });
            }
            return;
        } else if method == "close" {
            if awaited {
                out.push(StmtIr::Release {
                    handle: recv,
                    pool: None,
                    awaited: true,
                });
            }
            return;
        } else if matches!(
            method.as_str(),
            "fetch" | "fetchrow" | "fetchval" | "execute" | "executemany"
        ) {
            out.push(StmtIr::PoolQuery {
                line,
                callee,
                pool: recv,
            });
        } else {
            out.push(StmtIr::Call(CallIr {
                line,
                callee,
                local_name: None,
                external_modules: Vec::new(),
                arg_names,
                kw_args,
            }));
        }
    } else if let Some(name) = ident_name(&call.func) {
        if ctx.pool_ctors.contains(&name)
            || matches!(
                name.as_str(),
                "ConnectionPool" | "AsyncConnectionPool" | "create_pool"
            )
        {
            if let Some(binding) = target {
                out.push(StmtIr::NewPool { binding });
            }
            return;
        }
        let ext = ctx.external_for_symbol(&name);
        out.push(StmtIr::Call(CallIr {
            line,
            callee: name.clone(),
            local_name: ext.is_empty().then_some(name),
            external_modules: ext,
            arg_names,
            kw_args,
        }));
    }
    emit_fallback(target, pool_hint, out);
}

fn emit_fallback(target: Option<String>, pool_hint: bool, out: &mut Vec<StmtIr>) {
    if let Some(binding) = target {
        if pool_hint {
            out.push(StmtIr::OpaquePool { binding });
        } else {
            out.push(StmtIr::Clobber { binding });
        }
    }
}
