//! Python expression and call lowering for held-client analysis.
use super::super::model::{CallIr, StmtIr};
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
        emit_fallback(target, pool_hint, out);
        return;
    };
    let line = ctx.line(call.range().start().to_usize());
    let arg_names: Vec<_> = call.arguments.args.iter().map(ident_name).collect();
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
            }));
        } else if matches!(method.as_str(), "getconn" | "acquire") {
            out.push(StmtIr::Acquire {
                line,
                callee,
                pool: recv,
                binding: target,
                scoped_to_block: false,
            });
            return;
        } else if matches!(method.as_str(), "putconn" | "release") {
            if let Some(Some(handle)) = arg_names.first() {
                out.push(StmtIr::Release {
                    handle: handle.clone(),
                    pool: Some(recv),
                });
            }
            return;
        } else if method == "close" {
            out.push(StmtIr::Release {
                handle: recv,
                pool: None,
            });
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
