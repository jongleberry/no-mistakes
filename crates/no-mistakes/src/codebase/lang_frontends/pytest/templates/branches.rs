use super::{Bindings, Loader};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::Stmt;

impl<'a> Loader<'a> {
    pub(super) fn branches(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::If(branch) => {
                self.visit_expr(&branch.test);
                let initial = self.scope.clone();
                self.visit_body(&branch.body);
                let mut merged = self.scope.clone();
                let mut has_else = false;
                for clause in &branch.elif_else_clauses {
                    self.scope = initial.clone();
                    if let Some(test) = &clause.test {
                        self.visit_expr(test);
                    } else {
                        has_else = true;
                    }
                    self.visit_body(&clause.body);
                    merged.merge(self.scope.clone());
                }
                if !has_else {
                    merged.merge(initial);
                }
                self.scope = merged;
            }
            Stmt::Try(attempt) => {
                // An exception may interrupt the body before a later assignment.
                let mut interrupted = self.scope.clone();
                for step in &attempt.body {
                    self.visit_stmt(step);
                    interrupted.merge(self.scope.clone());
                }
                self.visit_body(&attempt.orelse);
                let mut completed = self.scope.clone();
                for handler in &attempt.handlers {
                    self.scope = interrupted.clone();
                    self.visit_except_handler(handler);
                    completed.merge(self.scope.clone());
                }
                self.scope = completed;
                self.visit_body(&attempt.finalbody);
            }
            Stmt::Match(branch) => {
                self.visit_expr(&branch.subject);
                let initial = self.scope.clone();
                let mut merged = initial.clone();
                for case in &branch.cases {
                    self.scope = initial.clone();
                    self.visit_match_case(case);
                    merged.merge(self.scope.clone());
                }
                self.scope = merged;
            }
            Stmt::For(branch) => {
                self.visit_expr(&branch.iter);
                let paths = self.paths_for(&branch.iter);
                let initial = self.scope.clone();
                self.bind(&branch.target, paths);
                self.loop_body(initial, &branch.body, &branch.orelse);
            }
            Stmt::While(branch) => {
                self.visit_expr(&branch.test);
                let initial = self.scope.clone();
                self.loop_body(initial, &branch.body, &branch.orelse);
            }
            _ => unreachable!(),
        }
    }

    fn loop_body(&mut self, initial: Bindings, body: &'a [Stmt], otherwise: &'a [Stmt]) {
        let outer_breaks = std::mem::take(&mut self.breaks);
        let outer_continues = std::mem::take(&mut self.continues);
        self.visit_body(body);
        let exits = std::mem::replace(&mut self.breaks, outer_breaks);
        self.scope
            .merge(std::mem::replace(&mut self.continues, outer_continues));
        self.scope.merge(initial);
        // Only normal completion executes the else clause.
        self.visit_body(otherwise);
        self.scope.merge(exits);
    }
}
