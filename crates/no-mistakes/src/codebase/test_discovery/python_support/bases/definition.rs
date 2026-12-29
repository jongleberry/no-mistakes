//! Inspect expressions evaluated when a package defines a function or class.
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt};

pub(super) fn may_rebind(stmt: &Stmt, member: &str) -> bool {
    let mut scan = Definition {
        member,
        in_class: false,
        found: false,
    };
    scan.visit_stmt(stmt);
    scan.found
}

struct Definition<'a> {
    member: &'a str,
    in_class: bool,
    found: bool,
}

impl<'a> Visitor<'a> for Definition<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            // A class normally writes to its own namespace. A global declaration
            // lets even a nested conditional or import write to the package.
            Stmt::Global(global) => {
                self.found |= global.names.iter().any(|id| id.as_str() == self.member);
            }
            Stmt::ClassDef(class) => {
                if let Some(args) = &class.arguments {
                    self.visit_arguments(args);
                }
                let previous = self.in_class;
                self.in_class = true;
                self.visit_body(&class.body);
                self.in_class = previous;
            }
            Stmt::FunctionDef(function) => {
                // Defaults run now, but the function body may never run.
                self.visit_parameters(&function.parameters);
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    self.visit_parameters(params);
                }
            }
            Expr::Named(named) if !self.in_class => {
                self.found |=
                    matches!(&*named.target, Expr::Name(name) if name.id.as_str() == self.member);
                self.visit_expr(&named.value);
            }
            _ => walk_expr(self, expr),
        }
    }
}
