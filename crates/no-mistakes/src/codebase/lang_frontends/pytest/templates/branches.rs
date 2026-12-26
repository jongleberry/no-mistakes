use super::Loader;
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::Stmt;

impl Loader {
    pub(super) fn branches(&mut self, stmt: &Stmt) {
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
                self.visit_body(&branch.body);
                self.scope.merge(initial);
                self.visit_body(&branch.orelse);
            }
            Stmt::While(branch) => {
                self.visit_expr(&branch.test);
                let initial = self.scope.clone();
                self.visit_body(&branch.body);
                self.scope.merge(initial);
                self.visit_body(&branch.orelse);
            }
            _ => unreachable!(),
        }
    }
}
