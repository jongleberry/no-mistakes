use super::retry::{assignment, name, subset};
use super::syntax::{kwarg, str_literal};
use crate::facts::{DynamoOpKind, DynamoOperationFact, DynamoPaginationState};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{CmpOp, Expr, ExprCall, ExprContext, Stmt, StmtWhile};
use ruff_text_size::{Ranged, TextSize};

const KEY: &str = "LastEvaluatedKey";

// Only follow an unconditional page replacement. A guard, early exit or
// mutation of the response can cap traversal independently of the request.
pub(super) fn continuation(node: &StmtWhile) -> Option<TextSize> {
    let Expr::Compare(test) = node.test.as_ref() else {
        return None;
    };
    let [key, response] = &*test.operands else {
        return None;
    };
    if *test.ops != [CmpOp::In] || str_literal(key).as_deref() != Some(KEY) {
        return None;
    }
    let response = name(response)?;
    let body = match node.body.as_slice() {
        [Stmt::Try(block)] if block.orelse.is_empty() && block.finalbody.is_empty() => {
            block.body.as_slice()
        }
        body => body,
    };
    let mut effects = Effects {
        response,
        blocked: false,
    };
    let mut replacement = None;
    for stmt in body {
        if let Some((_, value)) = assignment(stmt).filter(|(target, _)| *target == response) {
            let Expr::Call(call) = value else { return None };
            if replacement.is_some()
                || kwarg(call, "Limit").is_some()
                || !subset(kwarg(call, "ExclusiveStartKey")?, response, KEY)
            {
                return None;
            }
            replacement = Some(call.start());
            // Only the assignment target is exempt from the write check.
            effects.visit_expr(value);
            continue;
        }
        effects.visit_stmt(stmt);
    }
    replacement.filter(|_| !effects.blocked)
}

struct Effects<'a> {
    response: &'a str,
    blocked: bool,
}

impl Effects<'_> {
    fn on_response(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Attribute(a) => self.on_response(&a.value),
            Expr::Subscript(s) => self.on_response(&s.value),
            _ => name(expr) == Some(self.response),
        }
    }
}

impl<'ast> Visitor<'ast> for Effects<'_> {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        // Bindings in imports, definitions, patterns and exception handlers
        // are not ordinary Store expressions. Leave those scopes unproven.
        match stmt {
            Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::Return(_)
            | Stmt::Raise(_)
            | Stmt::Import(_)
            | Stmt::ImportFrom(_)
            | Stmt::FunctionDef(_)
            | Stmt::ClassDef(_)
            | Stmt::Match(_)
            | Stmt::Try(_) => self.blocked = true,
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.blocked |= match expr {
            Expr::Name(n) => n.ctx != ExprContext::Load && n.id.as_str() == self.response,
            Expr::Subscript(s) => s.ctx != ExprContext::Load && self.on_response(&s.value),
            Expr::Attribute(a) => a.ctx != ExprContext::Load && self.on_response(&a.value),
            Expr::Call(call) => matches!(call.func.as_ref(), Expr::Attribute(a)
                if self.on_response(&a.value)
                    && !matches!(a.attr.as_str(), "get" | "items" | "keys" | "values" | "copy")),
            _ => false,
        };
        visitor::walk_expr(self, expr);
    }
}

pub(super) fn apply(offset: Option<TextSize>, call: &ExprCall, op: &mut DynamoOperationFact) {
    if offset == Some(call.start())
        && matches!(op.operation, DynamoOpKind::Scan | DynamoOpKind::Query)
    {
        op.pagination = DynamoPaginationState::UnboundedPaginator;
    }
}
