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
        let mut repeating = false;
        self.iteration(generators, values, &mut skipped, &mut repeating);
        if repeating {
            let scope = self.scopes.last().expect("comprehension scope");
            let exits = self.exits.pop().expect("comprehension");
            exits.repeat_reads(&mut self.file, &scope.global_writes, true, |callee| {
                scope.global_writes.contains_key(callee)
                    && !scope.uncertain_globals.contains(callee)
            });
        }
        self.join_skipped(skipped);
    }

    fn iteration(
        &mut self,
        generators: &'a [ruff_python_ast::Comprehension],
        values: impl IntoIterator<Item = &'a Expr>,
        skipped: &mut Option<Branch>,
        repeating: &mut bool,
    ) {
        // The outer iterable was evaluated when the expression was created.
        for (i, generator) in generators.iter().enumerate() {
            if i != 0 {
                self.visit_expr(&generator.iter);
            }
            match populated_iterable(&generator.iter) {
                Some(false) => return,
                None => self.save_skipped(skipped),
                Some(true) => {}
            }
            // Reads in filters, values, and later iterables can see a previous iteration's writes.
            if !*repeating && self.executing() && may_repeat(&generator.iter) {
                self.exits.push(Exits::at(self.call_names.len()));
                *repeating = true;
            }
            self.visit_expr(&generator.target);
            for condition in &generator.ifs {
                self.visit_expr(condition);
                match condition {
                    Expr::BooleanLiteral(flag) if !flag.value => return,
                    Expr::BooleanLiteral(_) => {}
                    _ => self.save_skipped(skipped),
                }
            }
        }
        for value in values {
            self.visit_expr(value);
        }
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
