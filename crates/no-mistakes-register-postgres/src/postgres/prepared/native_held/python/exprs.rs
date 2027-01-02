//! Python expression and call lowering for held-client analysis.
use super::super::effect::note_effect;
use super::super::model::{push_binding_fallback, BindingKind, CallIr, StmtIr};
use super::effects::expr_effect;
use super::method_calls::extract_attr_call;
use super::nested::{extract_nested_expr, is_non_pool_ctor_expr, is_pool_ctor_expr};
use super::with_stmt::lower_call_args;
pub(super) use super::with_stmt::{attr_call, ident_name, recv_name, unwrap_await};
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
    let start = out.len();
    lower_expr(expr, target, kind, ctx, out);
    note_effect(expr_effect(expr), start, out);
}

fn lower_expr(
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
