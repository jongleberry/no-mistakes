//! Python `try` statement lowering.
use super::super::model::{Handler, StmtIr};
use super::super::try_body::lower_try_body;
use super::stmts::{extract_stmt, extract_stmts};
use super::PyCtx;
use ruff_python_ast::{ExceptHandler, Expr, Stmt};
use ruff_text_size::Ranged;

fn cannot_throw(stmt: &&Stmt) -> bool {
    matches!(stmt, Stmt::Return(r) if r.value.as_deref().is_none_or(Expr::is_name_expr))
}

pub(super) fn extract_try(t: &ruff_python_ast::StmtTry, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let (body, end_can_throw) = lower_try_body(&t.body, cannot_throw, |stmt, body| {
        extract_stmt(stmt, ctx, body);
    });
    let lower = |stmts: &[Stmt]| {
        let mut lowered = Vec::new();
        extract_stmts(stmts, ctx, &mut lowered);
        lowered
    };
    let handlers = t.handlers.iter().map(|handler| {
        let ExceptHandler::ExceptHandler(h) = handler;
        Handler {
            body: lower(&h.body),
            types: caught_types(h.type_.as_deref()),
            wider: Vec::new(),
            filtered: false,
            takes_cancellation: takes_cancellation(h.type_.as_deref()),
        }
    });
    out.push(StmtIr::Try {
        body,
        runs_defers: false,
        handlers: handlers.collect(),
        end_can_throw,
        else_body: lower(&t.orelse),
        finally_body: lower(&t.finalbody),
    });
}

/// The types that an `except` clause names. `None` takes every ordinary error: a bare `except`,
/// `Exception` or `BaseException`, alone or in a tuple.
fn caught_types(handled: Option<&Expr>) -> Option<Vec<String>> {
    match handled? {
        Expr::Tuple(types) => {
            let types = types.iter().map(|ty| caught_types(Some(ty)));
            Some(types.collect::<Option<Vec<_>>>()?.concat())
        }
        Expr::Name(name) if matches!(name.id.as_str(), "Exception" | "BaseException") => None,
        ty => Some(vec![type_path(ty)]),
    }
}

/// The dotted path of a type. Any other expression gets a name that matches nothing else.
fn type_path(ty: &Expr) -> String {
    match ty {
        Expr::Name(name) => name.id.to_string(),
        Expr::Attribute(path) => format!("{}.{}", type_path(&path.value), path.attr),
        other => format!("<{}>", other.range().start().to_u32()),
    }
}

/// Whether an `except` clause for this type takes an error that `except Exception` does not, such
/// as `asyncio.CancelledError`.
fn takes_cancellation(handled: Option<&Expr>) -> bool {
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
