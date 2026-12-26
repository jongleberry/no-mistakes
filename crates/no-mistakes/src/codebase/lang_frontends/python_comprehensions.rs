impl<'a> Reader<'a> {
    fn comprehension(
        &mut self,
        generators: &'a [ruff_python_ast::Comprehension],
        values: impl IntoIterator<Item = &'a Expr>,
    ) {
        self.visit_expr(&generators[0].iter);
        let outer = std::mem::take(&mut self.deferred);
        self.scopes.push(Scope::default());
        self.comprehension_body(generators, values);
        self.finish_scope();
        self.deferred = outer;
        self.scopes.pop();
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
        // The outer iterable was evaluated when the expression was created.
        for (i, generator) in generators.iter().enumerate() {
            if i != 0 {
                self.visit_expr(&generator.iter);
            }
            if populated_iterable(&generator.iter) == Some(false) {
                return;
            }
            self.visit_expr(&generator.target);
            for condition in &generator.ifs {
                self.visit_expr(condition);
                if matches!(condition, Expr::BooleanLiteral(flag) if !flag.value) {
                    return;
                }
            }
        }
        for value in values {
            self.visit_expr(value);
        }
    }
}
