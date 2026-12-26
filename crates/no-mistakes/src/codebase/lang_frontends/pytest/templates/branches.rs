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
                let initial = self.scope.clone();
                self.bind_iteration(&branch.target, &branch.iter);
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
        // Feed normal and continue exits back to the loop header. Bound work
        // per file, including nested loops and paths that grow on every pass.
        let mut header = self.scope.clone();
        let first = self.deferred.len();
        loop {
            self.visit_body(body);
            self.scope.merge(std::mem::take(&mut self.continues));
            self.scope.merge(header.clone());
            let expanding = self
                .scope
                .paths
                .values()
                .chain(self.scope.attributes.values())
                .any(|paths| paths.len() > 1024);
            if self.scope == header || self.loop_passes >= 64 || expanding {
                break;
            }
            self.loop_passes += 1;
            header = self.scope.clone();
            self.deferred.truncate(first);
        }
        let exits = std::mem::replace(&mut self.breaks, outer_breaks);
        self.continues = outer_continues;
        self.scope.merge(initial);
        // Only normal completion executes the else clause.
        self.visit_body(otherwise);
        self.scope.merge(exits);
    }
}

impl Bindings {
    pub(super) fn merge(&mut self, other: Self) {
        for (key, values) in other.imports {
            self.imports.entry(key).or_default().extend(values);
        }
        for (key, values) in other.attributes {
            self.attributes.entry(key).or_default().extend(values);
        }
        for (key, values) in other.paths {
            self.paths.entry(key).or_default().extend(values);
        }
    }
}
