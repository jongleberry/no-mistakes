use super::flow::flow;
use crate::carriers::Carry;
use crate::native_retry::Path;
use crate::python::{
    retry::{name, subset},
    syntax::int_literal,
};
use ruff_python_ast::{CmpOp, Expr, Stmt, StmtIf, UnaryOp};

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

// Whether `pending` still carries the leftovers when the next chunk reaches
// the retry loop at `start`.
pub(super) fn carried(target: Option<&Expr>, body: &[Stmt], start: u32, pending: &str) -> Carry {
    let binds_target = target.is_some_and(|t| {
        let mut names = Vec::new();
        super::super::collect_target(t, &mut names);
        names.contains(&pending)
    });
    if binds_target {
        return Carry::No;
    }
    flow(body, start, pending).of(pending)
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
