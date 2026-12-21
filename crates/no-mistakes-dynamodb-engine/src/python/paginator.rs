use super::bindings::{self, Binding, Scope};
use crate::facts::DynamoOpKind;
use ruff_python_ast::{Expr, ExprCall, Stmt};

pub(super) fn paginate_call<'a>(
    expr: &'a Expr,
    scope: &Scope,
) -> Option<(DynamoOpKind, &'a ExprCall)> {
    let Expr::Call(call) = expr else {
        return None;
    };
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    if attr.attr.as_str() != "paginate" {
        return None;
    }
    match bindings::resolve_expr(&attr.value, scope)? {
        Binding::Paginator(kind) => Some((kind, call)),
        _ => None,
    }
}

pub(super) fn has_early_exit(body: &[Stmt]) -> bool {
    scan_exits(body, false)
}

fn scan_exits(stmts: &[Stmt], nested_loop: bool) -> bool {
    stmts.iter().any(|stmt| stmt_has_exit(stmt, nested_loop))
}

fn stmt_has_exit(stmt: &Stmt, nested_loop: bool) -> bool {
    match stmt {
        Stmt::FunctionDef(_) | Stmt::ClassDef(_) => false,
        Stmt::Return(_) => true,
        Stmt::Break(_) => !nested_loop,
        Stmt::For(node) => scan_exits(&node.body, true) || scan_exits(&node.orelse, nested_loop),
        Stmt::While(node) => scan_exits(&node.body, true) || scan_exits(&node.orelse, nested_loop),
        Stmt::If(node) => {
            scan_exits(&node.body, nested_loop)
                || node
                    .elif_else_clauses
                    .iter()
                    .any(|clause| scan_exits(&clause.body, nested_loop))
        }
        Stmt::With(node) => scan_exits(&node.body, nested_loop),
        Stmt::Try(node) => try_has_exit(node, nested_loop),
        Stmt::Match(node) => node
            .cases
            .iter()
            .any(|case| scan_exits(&case.body, nested_loop)),
        _ => false,
    }
}

fn try_has_exit(node: &ruff_python_ast::StmtTry, nested_loop: bool) -> bool {
    let handler_exit = node.handlers.iter().any(|handler| {
        let ruff_python_ast::ExceptHandler::ExceptHandler(inner) = handler;
        scan_exits(&inner.body, nested_loop)
    });
    scan_exits(&node.body, nested_loop)
        || handler_exit
        || scan_exits(&node.orelse, nested_loop)
        || scan_exits(&node.finalbody, nested_loop)
}
