//! Find the function that owns a nonlocal name without crossing child scopes.
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprContext, Stmt, StmtFunctionDef};

pub(super) fn declares(node: &StmtFunctionDef, name: &str) -> bool {
    if node
        .parameters
        .iter_non_variadic_params()
        .any(|param| param.name().as_str() == name)
        || node
            .parameters
            .vararg
            .iter()
            .chain(node.parameters.kwarg.iter())
            .any(|param| param.name.as_str() == name)
    {
        return true;
    }
    let mut search = Declaration {
        name,
        local: false,
        nonlocal: false,
    };
    for stmt in &node.body {
        search.visit_stmt(stmt);
    }
    search.local && !search.nonlocal
}

struct Declaration<'a> {
    name: &'a str,
    local: bool,
    nonlocal: bool,
}

impl<'ast> Visitor<'ast> for Declaration<'_> {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match stmt {
            Stmt::FunctionDef(node) => self.local |= node.name.as_str() == self.name,
            Stmt::ClassDef(node) => self.local |= node.name.as_str() == self.name,
            Stmt::Nonlocal(node) => {
                self.nonlocal |= node.names.iter().any(|id| id.as_str() == self.name);
            }
            Stmt::Import(node) => {
                self.local |= node.names.iter().any(|alias| {
                    alias
                        .asname
                        .as_deref()
                        .unwrap_or_else(|| alias.name.split('.').next().unwrap_or_default())
                        == self.name
                });
            }
            Stmt::ImportFrom(node) => {
                self.local |= node
                    .names
                    .iter()
                    .any(|alias| alias.asname.as_deref().unwrap_or(&alias.name) == self.name);
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            Expr::Name(node) if node.ctx == ExprContext::Store => {
                self.local |= node.id.as_str() == self.name;
            }
            Expr::Lambda(_)
            | Expr::ListComp(_)
            | Expr::DictComp(_)
            | Expr::SetComp(_)
            | Expr::Generator(_) => {}
            _ => visitor::walk_expr(self, expr),
        }
    }
}
