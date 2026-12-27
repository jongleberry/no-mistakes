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

// Module summaries can run after any function that writes a global.
// Retain possible task origins without assuming an invocation order.
pub(in super::super) fn invalidate_globals(body: &[Stmt], scope: &mut super::Scope) {
    let mut globals = GlobalWrites(scope);
    for stmt in body {
        globals.visit_stmt(stmt);
    }
}

struct GlobalWrites<'a>(&'a mut super::Scope);

impl<'ast> Visitor<'ast> for GlobalWrites<'_> {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        use no_mistakes_dynamodb_engine::python::scope_flow::ScopeBinding;

        if let Stmt::Global(decl) = stmt {
            for name in &decl.names {
                let binding = self
                    .0
                    .entry(name.to_string())
                    .or_insert(super::Binding::Local);
                *binding = binding.clone().combine_uncertain(super::Binding::External);
                if let super::Binding::Uncertain(u) = binding {
                    u.mutable_global = true;
                }
            }
        }
        visitor::walk_stmt(self, stmt);
    }
}
