use super::{Collector, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, Stmt};

pub(super) fn visit(collector: &mut Collector<'_>, statement: &Stmt) {
    visitor::walk_stmt(&mut Bodies(collector), statement);
}

struct Bodies<'walk, 'source>(&'walk mut Collector<'source>);

impl<'ast> Visitor<'ast> for Bodies<'_, '_> {
    fn visit_expr(&mut self, _: &'ast Expr) {}

    fn visit_body(&mut self, body: &'ast [Stmt]) {
        self.0.statements(body, &mut Scope::new());
    }
}
