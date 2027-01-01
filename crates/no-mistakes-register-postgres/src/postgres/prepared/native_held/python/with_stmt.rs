//! Python `with` statement and call-argument lowering helpers.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::extract_expr;
use super::stmts::extract_stmts;
use super::PyCtx;
use ruff_python_ast::{Expr, ExprCall, Stmt, WithItem};
use ruff_text_size::Ranged;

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
        let base = recv_name(&a.value, ctx)?;
        let root = base.split('.').next().unwrap_or(&base);
        if matches!(root, "self" | "cls")
            || ctx.dotted_roots.contains(root)
            || (ctx.modules.contains_key(root) && !ctx.pool_mods.contains(root))
            || ctx.imported_syms.contains_key(root)
        {
            return Some(format!("{base}.{}", a.attr));
        }
    }
    None
}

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

pub(super) fn extract_with(
    items: &[WithItem],
    body_stmts: &[Stmt],
    ctx: &PyCtx,
    out: &mut Vec<StmtIr>,
) {
    let mut body = Vec::new();
    extract_stmts(body_stmts, ctx, &mut body);
    for item in items.iter().rev() {
        body = wrap_with_item(item, body, ctx);
    }
    out.extend(body);
}

fn wrap_with_item(item: &WithItem, body: Vec<StmtIr>, ctx: &PyCtx) -> Vec<StmtIr> {
    let binding = item.optional_vars.as_deref().and_then(ident_name);
    let mut pre = Vec::new();
    if let Expr::Call(call) = unwrap_await(&item.context_expr) {
        if let Expr::Attribute(attr) = &*call.func {
            let method = attr.attr.as_str();
            if matches!(method, "connection" | "acquire") {
                lower_call_args(call, ctx, &mut pre);
                let line = ctx.line(call.range().start().to_usize());
                if let Some(recv) = recv_name(&attr.value, ctx) {
                    pre.push(StmtIr::ScopedAcquire {
                        line,
                        callee: format!("{recv}.{method}"),
                        pool: recv,
                        binding,
                        body,
                        propagates_return: true,
                    });
                } else {
                    extract_expr(&attr.value, None, BindingKind::Unknown, ctx, &mut pre);
                    if ctx.has_driver_import() {
                        pre.push(StmtIr::Unanalyzable {
                            line,
                            callee: format!("<dynamic>.{method}"),
                        });
                    }
                    pre.push(StmtIr::Block {
                        body,
                        runs_defers: false,
                        propagates_return: true,
                    });
                }
                return pre;
            }
        }
    }
    extract_expr(
        &item.context_expr,
        binding,
        BindingKind::Unknown,
        ctx,
        &mut pre,
    );
    pre.push(StmtIr::Block {
        body,
        runs_defers: false,
        propagates_return: true,
    });
    pre
}

pub(super) fn resolve_fallback_ext(recv: &str, ctx: &PyCtx) -> Vec<String> {
    let mut ext_mods = ctx.external_for_symbol(recv);
    if ext_mods.is_empty() {
        if let Some((root, _)) = recv.split_once('.') {
            ext_mods = ctx.external_for_module(root);
            if ext_mods.is_empty() {
                ext_mods = ctx.external_for_symbol(root);
            }
        }
    }
    ext_mods
}

pub(super) fn lower_call_args(call: &ExprCall, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let u = BindingKind::Unknown;
    for arg in &call.arguments.args {
        if recv_name(arg, ctx).is_none() {
            extract_expr(arg, None, u, ctx, out);
        }
    }
    for kw in &call.arguments.keywords {
        if recv_name(&kw.value, ctx).is_none() {
            extract_expr(&kw.value, None, u, ctx, out);
        }
    }
}
