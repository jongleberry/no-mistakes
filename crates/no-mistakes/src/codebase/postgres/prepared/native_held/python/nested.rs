//! Recursive nested expression lowering for Python held-client analysis.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::{attr_call, extract_expr, ident_name, recv_name, unwrap_await};
use super::PyCtx;
use ruff_python_ast::{Expr, Stmt};

pub(super) fn seed_class_attrs(class_attrs: &[(String, bool)], body: &mut Vec<StmtIr>) {
    for (attr, is_pool) in class_attrs {
        body.push(if *is_pool {
            StmtIr::OpaquePool {
                binding: attr.clone(),
            }
        } else {
            StmtIr::NonPool {
                binding: attr.clone(),
            }
        });
    }
}

pub(super) fn collect_class_attrs(stmts: &[Stmt], ctx: &PyCtx) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for stmt in stmts {
        match stmt {
            Stmt::AnnAssign(a) => {
                if let Some(name) = ident_name(&a.target) {
                    out.push((
                        format!("self.{name}"),
                        ctx.is_pool_annotation(&a.annotation),
                    ));
                }
            }
            Stmt::FunctionDef(f) if f.name.as_str() == "__init__" => {
                for s in &f.body {
                    match s {
                        Stmt::AnnAssign(a) => {
                            if let Some(name) =
                                recv_name(&a.target, ctx).filter(|n| n.starts_with("self."))
                            {
                                out.push((name, ctx.is_pool_annotation(&a.annotation)));
                            }
                        }
                        Stmt::Assign(a) => {
                            if let Some(name) = a
                                .targets
                                .first()
                                .and_then(|t| recv_name(t, ctx))
                                .filter(|n| n.starts_with("self."))
                            {
                                if is_pool_ctor_expr(&a.value, ctx) {
                                    out.push((name, true));
                                } else if is_non_pool_ctor_expr(&a.value, ctx) {
                                    out.push((name, false));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub(super) fn is_non_pool_ctor_expr(expr: &Expr, ctx: &PyCtx) -> bool {
    let Expr::Call(call) = unwrap_await(expr) else {
        return false;
    };
    let name = if let Some((_, method)) = attr_call(call, ctx) {
        method
    } else if let Some(n) = ident_name(&call.func) {
        n
    } else {
        return false;
    };
    matches!(
        name.as_str(),
        "Lock" | "RLock" | "Semaphore" | "BoundedSemaphore" | "Condition"
    )
}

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
