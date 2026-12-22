use crate::native_retry::Path;
use crate::python::{
    retry::{name, subset},
    syntax::int_literal,
};
use ruff_python_ast::{
    helpers::{any_over_expr, any_over_stmt},
    CmpOp, Expr, Stmt, StmtIf, UnaryOp,
};
use ruff_text_size::Ranged;

pub(super) fn collects(
    stmt: &Stmt,
    mentions: &impl Fn(&Expr) -> bool,
    is_outer: &impl Fn(&str) -> bool,
) -> bool {
    match stmt {
        Stmt::For(f) => {
            any_over_expr(&f.iter, mentions) && f.body.iter().any(|s| writes_outer(s, is_outer))
        }
        Stmt::Expr(_) | Stmt::Assign(_) | Stmt::AugAssign(_) => {
            any_over_stmt(stmt, mentions) && writes_outer(stmt, is_outer)
        }
        _ => false,
    }
}

pub(super) fn empty(i: &StmtIf, pending: &str, out: &str, key: &str) -> bool {
    match i.test.as_ref() {
        Expr::UnaryOp(u) if u.op == UnaryOp::Not => {
            name(&u.operand) == Some(pending) || subset(&u.operand, out, key)
        }
        Expr::Compare(c) => {
            matches!(&*c.ops, [CmpOp::Eq])
                && matches!(&*c.operands, [_, v] if int_literal(v) == Some(0))
                && matches!(&c.operands[0], Expr::Call(call) if name(&call.func) == Some("len")
                    && matches!(&*call.arguments.args, [v] if name(v) == Some(pending) || subset(v, out, key)))
        }
        _ => false,
    }
}

fn root_name(mut expr: &Expr) -> Option<&str> {
    loop {
        match expr {
            Expr::Name(n) => return Some(n.id.as_str()),
            Expr::Attribute(a) => expr = &a.value,
            Expr::Subscript(s) => expr = &s.value,
            Expr::Call(c) => expr = &c.func,
            _ => return None,
        }
    }
}

fn writes_outer(stmt: &Stmt, is_outer: &impl Fn(&str) -> bool) -> bool {
    any_over_stmt(stmt, |e| match e {
        Expr::Call(c) => c
            .func
            .as_attribute_expr()
            .and_then(|a| root_name(&a.value))
            .is_some_and(is_outer),
        Expr::Name(n) if n.ctx.is_store() => is_outer(n.id.as_str()),
        Expr::Subscript(s) if s.ctx.is_store() => root_name(&s.value).is_some_and(is_outer),
        _ => false,
    })
}

pub(super) fn replaces(target: Option<&Expr>, body: &[Stmt], start: u32, pending: &str) -> bool {
    let writes = |e: &Expr| {
        e.as_name_expr().is_some_and(|n| {
            n.ctx.is_store() && n.id.as_str() == pending && n.start().to_u32() < start
        })
    };
    target.is_some_and(|t| any_over_expr(t, writes))
        || body
            .iter()
            .take_while(|s| s.start().to_u32() < start)
            .any(|s| any_over_stmt(s, writes))
}

#[derive(Clone, Copy)]
pub(super) struct Targets {
    pub(super) next: Path,
    pub(super) broken: Path,
    pub(super) continued: Path,
}

pub(super) fn is_sys_exit(expr: &Expr) -> bool {
    expr.as_call_expr()
        .and_then(|c| c.func.as_attribute_expr())
        .is_some_and(|a| a.attr.as_str() == "exit" && name(&a.value) == Some("sys"))
}

pub(super) fn exception(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Call(c) => exception(&c.func),
        Expr::Attribute(a) => Some(a.attr.as_str()),
        _ => name(expr),
    }
}

pub(super) fn catches(ty: &Expr, kind: Option<&str>) -> bool {
    if let Expr::Tuple(t) = ty {
        return t.elts.iter().any(|v| catches(v, kind));
    }
    match exception(ty) {
        Some("BaseException") => true,
        Some("Exception") => !matches!(
            kind,
            Some("SystemExit" | "KeyboardInterrupt" | "GeneratorExit")
        ),
        Some(id) => Some(id) == kind,
        None => false,
    }
}
