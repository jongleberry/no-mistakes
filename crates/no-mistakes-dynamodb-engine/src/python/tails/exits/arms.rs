//! The continuations of `try`, `match` and `elif` arms.
use super::helpers::Targets;
use super::walk::Uses;
use crate::native_retry::{branches, Path};
use crate::python::scope_flow::is_irrefutable_pattern;
use ruff_python_ast::{helpers::any_over_expr, StmtIf};

impl<'s, 'a: 's> Uses<'s, 'a, '_> {
    pub(super) fn try_stmt(&mut self, tr: &'a ruff_python_ast::StmtTry, t: Targets) -> Path {
        let end = if tr.finalbody.is_empty() {
            t
        } else {
            self.finally(&tr.finalbody, t)
        };
        let normal = Targets {
            next: self.block(&tr.orelse, end),
            ..end
        };
        let outer = self.handlers.len();
        self.catch(&tr.handlers, end);
        let result = self.block(&tr.body, normal);
        self.handlers.truncate(outer);
        result
    }

    pub(super) fn match_stmt(&mut self, m: &'a ruff_python_ast::StmtMatch, t: Targets) -> Path {
        if any_over_expr(&m.subject, |e| self.holds(e)) {
            return Path::Preserve;
        }
        let mut result = t.next;
        for case in m.cases.iter().rev() {
            let arm = self.block(&case.body, t);
            result = if case.guard.is_none() && is_irrefutable_pattern(&case.pattern) {
                arm
            } else {
                branches(arm, result)
            };
        }
        result
    }

    pub(super) fn elif_else(&mut self, i: &'a StmtIf, t: Targets) -> Path {
        let mut other = t.next;
        for c in i.elif_else_clauses.iter().rev() {
            other = match c.test.as_ref() {
                None => self.block(&c.body, t),
                Some(test) if any_over_expr(test, |e| self.holds(e)) => Path::Preserve,
                Some(_) => branches(self.block(&c.body, t), other),
            };
        }
        other
    }
}
