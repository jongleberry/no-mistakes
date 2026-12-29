use super::retry::{assignment, name, subset};
use super::syntax::{kwarg, str_literal};
use crate::facts::{DynamoOpKind, DynamoOperationFact, DynamoPaginationState};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{CmpOp, ExceptHandler, Expr, ExprCall, ExprContext, Stmt, StmtWhile};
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
    let mut effects = Effects {
        response,
        blocked: false,
        inner_loops: 0,
    };
    let mut replacement = None;
    for outer in &node.body {
        for stmt in effects.request_statements(outer) {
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
    }
    replacement.filter(|_| !effects.blocked)
}

struct Effects<'a> {
    response: &'a str,
    blocked: bool,
    inner_loops: usize,
}

impl Effects<'_> {
    // Only unwrap a single top-level suite. Keep guards and nested
    // replacements in the ordinary write check.
    fn request_statements<'a>(&mut self, stmt: &'a Stmt) -> &'a [Stmt] {
        match stmt {
            Stmt::Try(block) if block.orelse.is_empty() && block.finalbody.is_empty() => {
                for handler in &block.handlers {
                    self.visit_except_handler(handler);
                }
                &block.body
            }
            Stmt::With(block) => {
                for item in &block.items {
                    self.visit_with_item(item);
                }
                &block.body
            }
            _ => std::slice::from_ref(stmt),
        }
    }

    fn on_response(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Attribute(a) => self.on_response(&a.value),
            Expr::Subscript(s) => self.on_response(&s.value),
            _ => name(expr) == Some(self.response),
        }
    }
}

impl<'ast> Visitor<'ast> for Effects<'_> {
    fn visit_except_handler(&mut self, handler: &'ast ExceptHandler) {
        let ExceptHandler::ExceptHandler(h) = handler;
        self.blocked |= h
            .name
            .as_ref()
            .is_some_and(|id| id.as_str() == self.response);
        if let Some(ty) = &h.type_ {
            self.visit_expr(ty);
        }
        // Propagating the original error alone adds no page stop.
        if !matches!(h.body.as_slice(), [Stmt::Raise(r)] if r.exc.is_none()) {
            self.visit_body(&h.body);
        }
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        // Loop headers can bind or mutate the response. An else suite
        // targets the enclosing loop, so only the body adds a level.
        let nested = match stmt {
            Stmt::For(f) => {
                self.visit_expr(&f.iter);
                self.visit_expr(&f.target);
                Some((&f.body, &f.orelse))
            }
            Stmt::While(w) => {
                self.visit_expr(&w.test);
                Some((&w.body, &w.orelse))
            }
            _ => None,
        };
        if let Some((body, otherwise)) = nested {
            self.inner_loops += 1;
            self.visit_body(body);
            self.inner_loops -= 1;
            self.visit_body(otherwise);
            return;
        }
        match stmt {
            Stmt::Break(_) | Stmt::Continue(_) => self.blocked |= self.inner_loops == 0,
            // Stop on potential exits or bindings that lack Store expressions.
            Stmt::Assert(_)
            | Stmt::Return(_)
            | Stmt::Raise(_)
            | Stmt::Import(_)
            | Stmt::ImportFrom(_)
            | Stmt::FunctionDef(_)
            | Stmt::ClassDef(_)
            | Stmt::Match(_) => self.blocked = true,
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
