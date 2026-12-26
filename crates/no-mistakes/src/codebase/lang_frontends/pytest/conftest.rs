//! Module code of a `conftest.py` that reaches tests without a fixture name.
//!
//! pytest runs the module for every test below it. Definitions, imports and
//! plain values change nothing for a test that uses no fixture of the file. A
//! hook, a statement with an effect or a call of project code can.

use super::names::Names;
use super::reader::Reader;
use super::Scope;
use ruff_python_ast::visitor::{walk_expr, Visitor};
use ruff_python_ast::{ExceptHandler, Expr, Stmt};

impl Reader {
    /// Reads one statement. `nested` is one that may not run.
    pub(super) fn provider(&mut self, stmt: &Stmt, nested: bool, scope: &mut Scope) {
        let understood = match stmt {
            Stmt::Import(_) | Stmt::Pass(_) | Stmt::TypeAlias(_) => true,
            // `import pytest_asyncio` binds a module, which is never a hook.
            Stmt::ImportFrom(import) => !import.names.iter().any(|alias| {
                let bound = alias.asname.as_ref().unwrap_or(&alias.name);
                bound.starts_with("pytest_")
            }),
            Stmt::Expr(statement) => statement.value.is_literal_expr(),
            Stmt::FunctionDef(function) if !nested && !function.name.starts_with("pytest_") => {
                self.function(function, false, scope);
                self.names.declared(function).is_some()
                    || self.names.all_plain(&function.decorator_list)
            }
            Stmt::ClassDef(class) => self.names.all_plain(&class.decorator_list),
            Stmt::Assign(assign) => assign
                .targets
                .iter()
                .all(|target| self.binds(target, Some(&assign.value))),
            Stmt::AnnAssign(assign) => self.binds(&assign.target, assign.value.as_deref()),
            Stmt::If(branch) => {
                let mut tests = vec![&*branch.test];
                self.providers(&branch.body, scope);
                for clause in &branch.elif_else_clauses {
                    self.providers(&clause.body, scope);
                    tests.extend(&clause.test);
                }
                !tests.into_iter().any(|test| runs(&self.names, test))
            }
            Stmt::Try(attempt) => {
                self.providers(&attempt.body, scope);
                for ExceptHandler::ExceptHandler(handler) in &attempt.handlers {
                    self.providers(&handler.body, scope);
                }
                self.providers(&attempt.orelse, scope);
                self.providers(&attempt.finalbody, scope);
                true
            }
            _ => false,
        };
        self.facts.open |= !understood;
    }

    fn providers(&mut self, body: &[Stmt], scope: &mut Scope) {
        for stmt in body {
            self.provider(stmt, true, scope);
        }
    }

    /// Whether `target = value` only names a value. The value can be a fixture
    /// of another module, so its own name is kept.
    fn binds(&mut self, target: &Expr, value: Option<&Expr>) -> bool {
        let Expr::Name(target) = target else {
            return false;
        };
        let original = match value {
            Some(Expr::Name(name)) => Some(name.id.to_string()),
            Some(Expr::Attribute(attribute)) => Some(attribute.attr.to_string()),
            _ => None,
        };
        if let Some(original) = original {
            self.names.imported.insert(target.id.to_string(), original);
        }
        !target.id.starts_with("pytest_") && !value.is_some_and(|value| runs(&self.names, value))
    }
}

/// Whether evaluating `expr` can call project code or choose between fixtures.
pub(super) fn runs(names: &Names, expr: &Expr) -> bool {
    let mut calls = Calls {
        names,
        found: false,
    };
    calls.visit_expr(expr);
    calls.found
}

struct Calls<'n> {
    names: &'n Names,
    found: bool,
}

impl<'a> Visitor<'a> for Calls<'_> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        self.found |= match expr {
            Expr::Call(_) | Expr::Subscript(_) => !self.names.is_plain(expr),
            Expr::If(_) | Expr::BoolOp(_) | Expr::Await(_) | Expr::Named(_) => true,
            _ => false,
        };
        walk_expr(self, expr);
    }
}
