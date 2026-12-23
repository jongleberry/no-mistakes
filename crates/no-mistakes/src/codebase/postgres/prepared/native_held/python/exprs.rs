//! Python expression and call lowering for held-client analysis.
use super::super::model::{push_binding_fallback, BindingKind, CallIr, StmtIr};
use super::nested::{extract_nested_expr, is_non_pool_ctor_expr, is_pool_ctor_expr};
pub(super) use super::with_stmt::{attr_call, ident_name, recv_name, unwrap_await};
use super::with_stmt::{lower_call_args, resolve_fallback_ext};
use super::PyCtx;
use ruff_python_ast::Expr;
use ruff_text_size::Ranged;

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
    lower_call_args(call, ctx, out);
    let line = ctx.line(call.range().start().to_usize());
    let arg_names = call
        .arguments
        .args
        .iter()
        .map(|a| recv_name(a, ctx))
        .collect();
    let kw_args = call
        .arguments
        .keywords
        .iter()
        .filter_map(|kw| Some((kw.arg.as_ref()?.to_string(), recv_name(&kw.value, ctx))))
        .collect();
    if let Some((recv, method)) = attr_call(call, ctx) {
        if is_pool_ctor_expr(expr, ctx) {
            if let Some(binding) = target {
                out.push(StmtIr::NewPool { binding });
            }
            return;
        }
        if extract_attr_call(
            (recv, method),
            (line, awaited),
            (target.clone(), kind),
            (arg_names, kw_args),
            ctx,
            out,
        ) {
            return;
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
    } else if let Expr::Attribute(a) = &*call.func {
        extract_expr(&a.value, None, BindingKind::Unknown, ctx, out);
        out.push(StmtIr::MayThrow);
        if ctx.has_driver_import()
            && (a.attr.as_str() == "getconn" || (a.attr.as_str() == "acquire" && awaited))
        {
            out.push(StmtIr::Unanalyzable {
                line,
                callee: format!("<dynamic>.{}", a.attr),
            });
        }
    }
    let final_kind = if kind == BindingKind::Unknown && is_non_pool_ctor_expr(expr, ctx) {
        BindingKind::NonPool
    } else {
        kind
    };
    push_binding_fallback(target, final_kind, out);
}

type PyCallArgs = (Vec<Option<String>>, Vec<(String, Option<String>)>);

fn extract_attr_call(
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
