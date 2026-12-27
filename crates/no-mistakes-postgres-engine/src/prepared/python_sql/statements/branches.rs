use super::{BindingVisitor, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Stmt, StmtIf, StmtMatch, StmtTry};

fn intersect(common: &mut Scope, path: &Scope) {
    common.retain(|name, proof| path.get(name) == Some(proof));
}

impl<'ast> BindingVisitor<'_, '_, 'ast> {
    pub(super) fn walk(&mut self, statement: &'ast Stmt) {
        match statement {
            Stmt::For(node) => {
                // The iterable runs once, before any loop target or body write.
                self.visit_expr(&node.iter);
                self.visit_expr(&node.target);
                super::names::hide_target(self.names, &node.target);
                super::Writes::collect(&node.body).exclude_writes(self.names);
                self.visit_body(&node.body);
                self.visit_body(&node.orelse);
            }
            Stmt::While(node) => {
                let mut writes = super::Writes::collect(&node.body);
                writes.visit_expr(&node.test);
                writes.exclude_writes(self.names);
                visitor::walk_stmt(self, statement);
            }
            Stmt::If(node) => self.conditional(node),
            Stmt::Match(node) => self.cases(node),
            Stmt::Try(node) => self.attempt(node),
            _ => visitor::walk_stmt(self, statement),
        }
    }

    fn branch(&mut self, body: &'ast [Stmt]) -> Scope {
        let mut path = self.names.clone();
        self.collector
            .block(body, &mut path, self.class_outer, self.deferred);
        path
    }

    fn conditional(&mut self, node: &'ast StmtIf) {
        self.visit_expr(&node.test);
        // Only failed tests precede the next guard. Save body effects for the join.
        let mut common = self.branch(&node.body);
        for clause in &node.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.visit_expr(test);
            }
            intersect(&mut common, &self.branch(&clause.body));
        }
        intersect(self.names, &common);
    }

    fn cases(&mut self, node: &'ast StmtMatch) {
        self.visit_expr(&node.subject);
        let mut common = self.names.clone();
        for case in &node.cases {
            let mut saved = self.names.clone();
            self.visit_pattern(&case.pattern);
            if let Some(guard) = &case.guard {
                self.visit_expr(guard);
                // A successful pattern keeps its captures even when its guard fails.
                intersect(&mut saved, self.names);
            }
            intersect(&mut common, &self.branch(&case.body));
            *self.names = saved;
        }
        intersect(self.names, &common);
    }

    fn attempt(&mut self, node: &'ast StmtTry) {
        let mut success = self.branch(&node.body);
        // An exception can interrupt the try suite before any assignment.
        intersect(self.names, &success);
        let mut common = self.names.clone();
        for handler in &node.handlers {
            let saved = self.names.clone();
            self.visit_except_handler(handler);
            intersect(&mut common, self.names);
            *self.names = saved;
        }
        // Visit handlers before else to keep finding IDs in source order.
        self.collector
            .block(&node.orelse, &mut success, self.class_outer, self.deferred);
        intersect(self.names, &common);
        intersect(self.names, &success);
        self.collector
            .block(&node.finalbody, self.names, self.class_outer, self.deferred);
    }
}
