//! Lowering of Python operands and arms that may not run.
use super::super::model::{BindingKind, StmtIr};
use super::super::null_check::{push_branch, NullCheck};
use super::exprs::{extract_expr, recv_name};
use super::PyCtx;
use ruff_python_ast::{BoolOp, CmpOp, Expr, ExprIf, UnaryOp};

/// Lowers the operands of `and` / `or`: each one after the first runs only if the previous did
/// not decide the result.
pub(super) fn extract_operands(op: BoolOp, operands: &[Expr], ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let Some((first, rest)) = operands.split_first() else {
        return;
    };
    extract_expr(first, None, BindingKind::Unknown, ctx, out);
    let mut arm = Vec::new();
    extract_operands(op, rest, ctx, &mut arm);
    if !arm.is_empty() {
        let check = null_check(first, ctx).map(|check| NullCheck {
            true_when_set: check.true_when_set == (op == BoolOp::And),
            ..check
        });
        push_branch(check, vec![arm], false, out);
    }
}

pub(super) fn extract_ternary(expr: &ExprIf, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    extract_expr(&expr.test, None, BindingKind::Unknown, ctx, out);
    let arms = [&expr.body, &expr.orelse].map(|arm| {
        let mut lowered = Vec::new();
        extract_expr(arm, None, BindingKind::Unknown, ctx, &mut lowered);
        lowered
    });
    if arms.iter().any(|arm| !arm.is_empty()) {
        push_branch(null_check(&expr.test, ctx), arms.into(), true, out);
    }
}

/// Recognizes `conn`, `not conn`, `conn is None` and `conn is not None`.
pub(super) fn null_check(test: &Expr, ctx: &PyCtx) -> Option<NullCheck> {
    match test {
        Expr::UnaryOp(unary) if unary.op == UnaryOp::Not => {
            let check = null_check(&unary.operand, ctx)?;
            Some(NullCheck {
                true_when_set: !check.true_when_set,
                ..check
            })
        }
        Expr::Compare(compare) => {
            let ([op], [name, Expr::NoneLiteral(_)]) = (&*compare.ops, &*compare.operands) else {
                return None;
            };
            matches!(op, CmpOp::Is | CmpOp::IsNot).then_some(NullCheck {
                name: recv_name(name, ctx)?,
                true_when_set: *op == CmpOp::IsNot,
            })
        }
        _ => Some(NullCheck {
            name: recv_name(test, ctx)?,
            true_when_set: true,
        }),
    }
}

/// Whether an `except` clause for this type takes every ordinary error: a bare `except`,
/// `Exception` or `BaseException`, alone or in a tuple.
pub(super) fn catches_everything(handled: Option<&Expr>) -> bool {
    match handled {
        None => true,
        Some(Expr::Name(name)) => matches!(name.id.as_str(), "Exception" | "BaseException"),
        Some(Expr::Tuple(types)) => types.iter().any(|ty| catches_everything(Some(ty))),
        Some(_) => false,
    }
}

/// Whether an `except` clause for this type takes an error that `except Exception` does not, such
/// as `asyncio.CancelledError`.
pub(super) fn takes_cancellation(handled: Option<&Expr>) -> bool {
    let name = match handled {
        None => return true,
        Some(Expr::Tuple(types)) => return types.iter().any(|ty| takes_cancellation(Some(ty))),
        Some(Expr::Name(name)) => name.id.as_str(),
        Some(Expr::Attribute(path)) => path.attr.as_str(),
        Some(_) => return false,
    };
    matches!(
        name,
        "BaseException" | "CancelledError" | "KeyboardInterrupt" | "SystemExit"
    )
}
