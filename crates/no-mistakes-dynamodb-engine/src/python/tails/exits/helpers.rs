use crate::native_retry::Path;
use crate::python::{
    retry::{name, subset},
    syntax::int_literal,
};
use ruff_python_ast::{helpers::any_over_expr, CmpOp, Expr, Stmt, StmtIf, UnaryOp};
use ruff_text_size::Ranged;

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

pub(super) fn replaces(target: Option<&Expr>, body: &[Stmt], start: u32, pending: &str) -> bool {
    let binds_target = target.is_some_and(|t| {
        let mut names = Vec::new();
        super::super::collect_target(t, &mut names);
        names.contains(&pending)
    });
    binds_target || replaces_in_body(body, start, pending)
}

fn replaces_in_body(body: &[Stmt], start: u32, pending: &str) -> bool {
    let uses = |e: &Expr| any_over_expr(e, |x| name(x) == Some(pending));
    for stmt in body {
        if stmt.start().to_u32() >= start {
            break;
        }
        if stmt.end().to_u32() >= start {
            return match stmt {
                Stmt::With(w) => replaces_in_body(&w.body, start, pending),
                Stmt::Try(t) => replaces_in_body(&t.body, start, pending),
                _ => false,
            };
        }
        let replaced = match stmt {
            Stmt::Assign(a) => {
                a.targets.iter().any(|t| name(t) == Some(pending)) && !uses(&a.value)
            }
            Stmt::AnnAssign(a) => {
                name(&a.target) == Some(pending) && a.value.as_deref().is_some_and(|v| !uses(v))
            }
            _ => false,
        };
        if replaced {
            return true;
        }
    }
    false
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
