impl<'a> Reader<'a> {
    fn comprehension(
        &mut self,
        generators: &'a [ruff_python_ast::Comprehension],
        values: impl IntoIterator<Item = &'a Expr>,
    ) {
        self.visit_expr(&generators[0].iter);
        let pending = self.deferred.len();
        self.scopes.push(Scope {
            executing: self.executing(),
            ..Scope::default()
        });
        self.comprehension_body(generators, values);
        self.finish_nested(pending);
        self.finish_executed_scope(false);
    }

    fn comprehension_body(
        &mut self,
        generators: &'a [ruff_python_ast::Comprehension],
        values: impl IntoIterator<Item = &'a Expr>,
    ) {
        self.scopes
            .last_mut()
            .expect("comprehension scope")
            .comprehension = true;
        let mut skipped = None;
        // The outer iterable was evaluated when the expression was created.
        for (i, generator) in generators.iter().enumerate() {
            if i != 0 {
                self.visit_expr(&generator.iter);
            }
            match populated_iterable(&generator.iter) {
                Some(false) => return self.join_skipped(skipped),
                None => self.save_skipped(&mut skipped),
                Some(true) => {}
            }
            self.visit_expr(&generator.target);
            for condition in &generator.ifs {
                self.visit_expr(condition);
                match condition {
                    Expr::BooleanLiteral(flag) if !flag.value => return self.join_skipped(skipped),
                    Expr::BooleanLiteral(_) => {}
                    _ => self.save_skipped(&mut skipped),
                }
            }
        }
        for value in values {
            self.visit_expr(value);
        }
        self.join_skipped(skipped);
    }

    fn save_skipped(&mut self, skipped: &mut Option<Branch>) {
        if self.executing() {
            match skipped {
                Some(state) => state.merge(Branch::save(self), self),
                None => *skipped = Some(Branch::save(self)),
            }
        }
    }

    fn join_skipped(&mut self, skipped: Option<Branch>) {
        if let Some(mut state) = skipped {
            state.merge(Branch::save(self), self);
            state.restore(self);
        }
    }
}
