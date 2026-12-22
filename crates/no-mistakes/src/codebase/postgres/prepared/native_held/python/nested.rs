//! Recursive nested expression lowering for Python held-client analysis.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::{attr_call, extract_expr, ident_name, unwrap_await};
use super::PyCtx;
use ruff_python_ast::Expr;

pub(super) fn extract_nested_expr(expr: &Expr, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let u = BindingKind::Unknown;
    match expr {
        Expr::BoolOp(b) => b
            .values
            .iter()
            .for_each(|v| extract_expr(v, None, u, ctx, out)),
        Expr::BinOp(b) => {
            extract_expr(&b.left, None, u, ctx, out);
            extract_expr(&b.right, None, u, ctx, out);
        }
        Expr::UnaryOp(un) => extract_expr(&un.operand, None, u, ctx, out),
        Expr::Compare(c) => c
            .operands
            .iter()
            .for_each(|v| extract_expr(v, None, u, ctx, out)),
        Expr::If(i) => {
            extract_expr(&i.test, None, u, ctx, out);
            extract_expr(&i.body, None, u, ctx, out);
            extract_expr(&i.orelse, None, u, ctx, out);
        }
        Expr::List(l) => l
            .elts
            .iter()
            .for_each(|e| extract_expr(e, None, u, ctx, out)),
        Expr::Tuple(t) => t
            .elts
            .iter()
            .for_each(|e| extract_expr(e, None, u, ctx, out)),
        Expr::Set(s) => s
            .elts
            .iter()
            .for_each(|e| extract_expr(e, None, u, ctx, out)),
        Expr::Dict(d) => {
            for item in &d.items {
                if let Some(k) = &item.key {
                    extract_expr(k, None, u, ctx, out);
                }
                extract_expr(&item.value, None, u, ctx, out);
            }
        }
        Expr::Subscript(s) => {
            extract_expr(&s.value, None, u, ctx, out);
            extract_expr(&s.slice, None, u, ctx, out);
        }
        Expr::Attribute(a) => extract_expr(&a.value, None, u, ctx, out),
        Expr::Starred(s) => extract_expr(&s.value, None, u, ctx, out),
        Expr::Named(n) => extract_expr(&n.value, ident_name(&n.target), u, ctx, out),
        other => extract_misc_expr(other, ctx, out),
    }
}

fn extract_misc_expr(expr: &Expr, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    match expr {
        Expr::ListComp(c) => walk_comp(&c.generators, Some(&c.elt), None, ctx, out),
        Expr::SetComp(c) => walk_comp(&c.generators, Some(&c.elt), None, ctx, out),
        Expr::Generator(c) => walk_comp(&c.generators, Some(&c.elt), None, ctx, out),
        Expr::DictComp(c) => walk_comp(&c.generators, c.key.as_deref(), Some(&c.value), ctx, out),
        other => extract_yield_or_fstring(other, ctx, out),
    }
}

fn extract_yield_or_fstring(expr: &Expr, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let u = BindingKind::Unknown;
    match expr {
        Expr::Yield(y) => {
            if let Some(v) = &y.value {
                extract_expr(v, None, u, ctx, out);
            }
        }
        Expr::YieldFrom(y) => extract_expr(&y.value, None, u, ctx, out),
        Expr::Slice(s) => {
            for e in [&s.lower, &s.upper, &s.step].into_iter().flatten() {
                extract_expr(e, None, u, ctx, out);
            }
        }
        Expr::FString(f) => {
            for part in f.value.elements() {
                if let ruff_python_ast::InterpolatedStringElement::Interpolation(i) = part {
                    extract_expr(&i.expression, None, u, ctx, out);
                }
            }
        }
        _ => {}
    }
}

fn walk_comp(
    gens: &[ruff_python_ast::Comprehension],
    e1: Option<&Expr>,
    e2: Option<&Expr>,
    ctx: &PyCtx,
    out: &mut Vec<StmtIr>,
) {
    let u = BindingKind::Unknown;
    for g in gens {
        extract_expr(&g.iter, None, u, ctx, out);
        for cond in &g.ifs {
            extract_expr(cond, None, u, ctx, out);
        }
    }
    if let Some(e) = e1 {
        extract_expr(e, None, u, ctx, out);
    }
    if let Some(e) = e2 {
        extract_expr(e, None, u, ctx, out);
    }
}

pub(super) fn is_builtin_non_pool_type(name: &str) -> bool {
    matches!(
        name,
        "str"
            | "int"
            | "float"
            | "bool"
            | "bytes"
            | "bytearray"
            | "complex"
            | "list"
            | "dict"
            | "set"
            | "frozenset"
            | "tuple"
            | "range"
            | "slice"
            | "None"
    )
}

pub(super) fn is_stdlib_non_pool_module(module: &str) -> bool {
    let root = module.split('.').next().unwrap_or(module);
    matches!(
        root,
        "asyncio"
            | "threading"
            | "multiprocessing"
            | "queue"
            | "logging"
            | "pathlib"
            | "datetime"
            | "decimal"
            | "uuid"
            | "re"
            | "io"
            | "json"
            | "http"
            | "urllib"
            | "collections"
            | "sqlite3"
            | "ssl"
            | "socket"
            | "csv"
            | "email"
            | "os"
            | "sys"
    )
}

pub(super) fn is_non_pool_ctor_expr(expr: &Expr, ctx: &PyCtx) -> bool {
    let Expr::Call(call) = unwrap_await(expr) else {
        return false;
    };
    if let Some((recv, _)) = attr_call(call, ctx) {
        return ctx
            .modules
            .get(&recv)
            .is_some_and(|m| is_stdlib_non_pool_module(m));
    }
    ident_name(&call.func).is_some_and(|name| {
        ctx.imported_syms
            .get(&name)
            .is_some_and(|(m, _, level)| *level == 0 && is_stdlib_non_pool_module(m))
            || is_builtin_non_pool_type(&name)
            || name == "object"
    })
}

pub(super) fn is_pool_ctor_expr(expr: &Expr, ctx: &PyCtx) -> bool {
    let Expr::Call(call) = unwrap_await(expr) else {
        return false;
    };
    if let Some((recv, method)) = attr_call(call, ctx) {
        ctx.pool_mods.contains(&recv)
            && matches!(
                method.as_str(),
                "ConnectionPool" | "AsyncConnectionPool" | "create_pool"
            )
    } else if let Some(name) = ident_name(&call.func) {
        ctx.pool_ctors.contains(&name)
    } else {
        false
    }
}
