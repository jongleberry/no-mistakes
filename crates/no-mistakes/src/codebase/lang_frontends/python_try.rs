impl<'a> Reader<'a> {
    fn try_block(&mut self, block: &'a ruff_python_ast::StmtTry) {
        let start = self.scopes.last().expect("scope").returns.len();
        // A handler may start after any completed statement.
        let mut initial = Branch::save(self);
        for stmt in &block.body {
            self.visit_stmt(stmt);
            if !block.handlers.is_empty() {
                initial.merge(Branch::save(self), self);
            }
            if terminates(stmt) {
                break;
            }
        }
        if !block.body.iter().any(terminates) {
            self.visit_body(&block.orelse);
        }
        let mut joined = Branch::save(self);
        for handler in &block.handlers {
            initial.clone().restore(self);
            self.visit_except_handler(handler);
            joined.merge(Branch::save(self), self);
        }
        let returning = self.scopes.last().expect("scope").returns.len() > start;
        if returning && !block.finalbody.is_empty() {
            // Returns from this try also run the finalizer. Join their inputs
            // once so nested finalizers cannot multiply the traversal cost.
            let pending = self
                .scopes
                .last_mut()
                .expect("scope")
                .returns
                .split_off(start);
            for exit in pending {
                joined.merge(exit, self);
            }
        }
        joined.restore(self);
        self.visit_body(&block.finalbody);
        if !block.finalbody.is_empty()
            && !block.finalbody.iter().any(terminates)
            && self.scopes.last().expect("scope").executing
            && returning
        {
            let exit = Branch::save(self);
            self.scopes.last_mut().expect("scope").returns.push(exit);
        }
    }
}

impl<'a> Reader<'a> {
    fn match_block(&mut self, block: &'a ruff_python_ast::StmtMatch) {
        self.visit_expr(&block.subject);
        let initial = Branch::save(self);
        let mut joined = initial.clone();
        for case in &block.cases {
            initial.clone().restore(self);
            self.visit_match_case(case);
            joined.merge(Branch::save(self), self);
        }
        joined.restore(self);
    }
}
