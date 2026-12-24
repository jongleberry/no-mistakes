//! Which Python code can fail without a call.
use super::super::effect::Effect;
use super::super::model::StmtIr;
use super::exprs::recv_name;
use super::PyCtx;
use ruff_python_ast::{CmpOp, Expr, Stmt};

pub(super) fn expr_effect(expr: &Expr) -> Effect {
    match expr {
        Expr::Await(awaited) if !awaited.value.is_call_expr() => Effect::Throws,
        Expr::Yield(_) | Expr::YieldFrom(_) | Expr::Subscript(_) => Effect::Throws,
        _ if cannot_fail(expr) => Effect::None,
        _ => Effect::Undecided,
    }
}

fn cannot_fail(expr: &Expr) -> bool {
    match expr {
        Expr::Name(_) | Expr::Lambda(_) => true,
        Expr::Tuple(tuple) => tuple.elts.iter().all(cannot_fail),
        Expr::List(list) => list.elts.iter().all(cannot_fail),
        Expr::BoolOp(operation) => operation.values.iter().all(cannot_fail),
        Expr::UnaryOp(unary) => unary.op.is_not() && cannot_fail(&unary.operand),
        Expr::Compare(compare) => {
            let identity = |op: &CmpOp| matches!(op, CmpOp::Is | CmpOp::IsNot);
            compare.ops.iter().all(identity) && compare.operands.iter().all(cannot_fail)
        }
        _ => expr.is_literal_expr(),
    }
}

/// Whether a statement runs code of its own that may fail, next to its expressions and body: the
/// iterator of a loop, a context manager, an operator, an import or a class body.
pub(super) fn stmt_is_undecided(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::For(_)
        | Stmt::With(_)
        | Stmt::Match(_)
        | Stmt::AugAssign(_)
        | Stmt::Import(_)
        | Stmt::ImportFrom(_)
        | Stmt::ClassDef(_) => true,
        Stmt::FunctionDef(func) => !func.decorator_list.is_empty(),
        _ => false,
    }
}

/// The effect of assigning a value that has none: `job.state = "done"` can run a setter.
pub(super) fn target_effect(targets: &[Expr], out: &[StmtIr], ctx: &PyCtx) -> Effect {
    let binds = |stmt: &StmtIr| matches!(stmt, StmtIr::Copy { .. } | StmtIr::Clobber { .. });
    let plain = targets
        .iter()
        .all(|target| recv_name(target, ctx).is_some());
    if plain || !out.iter().all(binds) {
        Effect::None
    } else {
        Effect::Undecided
    }
}
