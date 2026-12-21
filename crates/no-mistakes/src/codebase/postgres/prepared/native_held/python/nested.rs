//! Recursive nested expression lowering for Python held-client analysis.
use super::super::model::StmtIr;
use super::exprs::{attr_call, extract_expr, ident_name, unwrap_await};
use super::PyCtx;
use ruff_python_ast::Expr;

pub(super) fn extract_nested_expr(expr: &Expr, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    match expr {
        Expr::BoolOp(b) => b
            .values
            .iter()
            .for_each(|v| extract_expr(v, None, false, ctx, out)),
        Expr::BinOp(b) => {
            extract_expr(&b.left, None, false, ctx, out);
            extract_expr(&b.right, None, false, ctx, out);
        }
        Expr::UnaryOp(u) => extract_expr(&u.operand, None, false, ctx, out),
        Expr::Compare(c) => c
            .operands
            .iter()
            .for_each(|v| extract_expr(v, None, false, ctx, out)),
        Expr::If(i) => {
            extract_expr(&i.test, None, false, ctx, out);
            extract_expr(&i.body, None, false, ctx, out);
            extract_expr(&i.orelse, None, false, ctx, out);
        }
        Expr::List(l) => l
            .elts
            .iter()
            .for_each(|e| extract_expr(e, None, false, ctx, out)),
        Expr::Tuple(t) => t
            .elts
            .iter()
            .for_each(|e| extract_expr(e, None, false, ctx, out)),
        Expr::Set(s) => s
            .elts
            .iter()
            .for_each(|e| extract_expr(e, None, false, ctx, out)),
        Expr::Dict(d) => {
            for item in &d.items {
                if let Some(k) = &item.key {
                    extract_expr(k, None, false, ctx, out);
                }
                extract_expr(&item.value, None, false, ctx, out);
            }
        }
        Expr::Subscript(s) => {
            extract_expr(&s.value, None, false, ctx, out);
            extract_expr(&s.slice, None, false, ctx, out);
        }
        Expr::Attribute(a) => extract_expr(&a.value, None, false, ctx, out),
        Expr::Starred(s) => extract_expr(&s.value, None, false, ctx, out),
        Expr::Named(n) => extract_expr(&n.value, ident_name(&n.target), false, ctx, out),
        _ => {}
    }
}

pub(super) fn is_pool_ctor_expr(expr: &Expr, ctx: &PyCtx) -> bool {
    let Expr::Call(call) = unwrap_await(expr) else {
        return false;
    };
    if let Some((recv, method)) = attr_call(call, ctx) {
        (ctx.pool_mods.contains(&recv) || matches!(recv.as_str(), "psycopg_pool" | "asyncpg"))
            && matches!(
                method.as_str(),
                "ConnectionPool" | "AsyncConnectionPool" | "create_pool"
            )
    } else if let Some(name) = ident_name(&call.func) {
        ctx.pool_ctors.contains(&name)
            || matches!(
                name.as_str(),
                "ConnectionPool" | "AsyncConnectionPool" | "create_pool"
            )
    } else {
        false
    }
}
