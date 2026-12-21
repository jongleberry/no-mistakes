//! Python expression and call lowering for held-client analysis.
use super::super::model::{push_binding_fallback, BindingKind, CallIr, StmtIr};
use super::nested::{extract_nested_expr, is_non_pool_ctor_expr, is_pool_ctor_expr};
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

pub(super) fn attr_call(call: &ExprCall, ctx: &PyCtx) -> Option<(String, String)> {
    let Expr::Attribute(a) = &*call.func else {
        return None;
    };
    let recv = recv_name(&a.value, ctx)?;
    Some((recv, a.attr.to_string()))
}

pub(super) fn recv_name(expr: &Expr, ctx: &PyCtx) -> Option<String> {
    if let Some(name) = ident_name(expr) {
        return Some(name);
    }
    if let Expr::Attribute(a) = expr {
        if let Some(base) = ident_name(&a.value) {
            if matches!(base.as_str(), "self" | "cls")
                || (ctx.modules.contains_key(&base) && !ctx.pool_mods.contains(&base))
            {
                return Some(format!("{base}.{}", a.attr));
            }
        }
    }
    None
}

pub(super) fn extract_expr(
    expr: &Expr,
    target: Option<String>,
    kind: BindingKind,
    ctx: &PyCtx,
    out: &mut Vec<StmtIr>,
) {
    let awaited = matches!(expr, Expr::Await(_));
    let expr = unwrap_await(expr);
    if let Some(src) = recv_name(expr, ctx) {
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
        push_binding_fallback(target, kind, out);
        return;
    };
    for arg in &call.arguments.args {
        if recv_name(arg, ctx).is_none() {
            extract_expr(arg, None, BindingKind::Unknown, ctx, out);
        }
    }
    for kw in &call.arguments.keywords {
        if recv_name(&kw.value, ctx).is_none() {
            extract_expr(&kw.value, None, BindingKind::Unknown, ctx, out);
        }
    }
    let line = ctx.line(call.range().start().to_usize());
    let arg_names: Vec<_> = call
        .arguments
        .args
        .iter()
        .map(|a| recv_name(a, ctx))
        .collect();
    let kw_args: Vec<_> = call
        .arguments
        .keywords
        .iter()
        .filter_map(|kw| {
            let name = kw.arg.as_ref()?.to_string();
            Some((name, recv_name(&kw.value, ctx)))
        })
        .collect();
    if let Some((recv, method)) = attr_call(call, ctx) {
        if is_pool_ctor_expr(expr, ctx) {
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
        } else if method == "getconn" || (method == "acquire" && awaited) {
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
            let root_ext = recv
                .split_once('.')
                .map_or_else(Vec::new, |(root, _)| ctx.external_for_module(root));
            out.push(StmtIr::Call(CallIr {
                line,
                callee,
                local_name: None,
                external_modules: root_ext,
                arg_names,
                kw_args,
            }));
        }
    } else if let Some(name) = ident_name(&call.func) {
        if is_pool_ctor_expr(expr, ctx) {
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
    let final_kind = if kind == BindingKind::Unknown && is_non_pool_ctor_expr(expr, ctx) {
        BindingKind::NonPool
    } else {
        kind
    };
    push_binding_fallback(target, final_kind, out);
}
