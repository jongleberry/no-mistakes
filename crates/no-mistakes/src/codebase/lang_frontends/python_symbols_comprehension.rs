impl Reader<'_> {
    fn comprehension(&mut self, generators: &[ruff_python_ast::Comprehension], expr: &Expr) {
        if let Some(first) = generators.first() {
            self.visit_expr(&first.iter);
        }
        self.scopes.push(Scope {
            comprehension: true,
            ..Scope::default()
        });
        for generator in generators {
            self.bind_target(&generator.target, None, generator.start().to_u32());
        }
        match expr {
            Expr::ListComp(comprehension) => self.visit_expr(&comprehension.elt),
            Expr::SetComp(comprehension) => self.visit_expr(&comprehension.elt),
            Expr::Generator(comprehension) => self.visit_expr(&comprehension.elt),
            Expr::DictComp(comprehension) => {
                if let Some(key) = &comprehension.key {
                    self.visit_expr(key);
                }
                self.visit_expr(&comprehension.value);
            }
            _ => walk_expr(self, expr),
        }
        for generator in generators {
            self.visit_expr(&generator.target);
            for condition in &generator.ifs {
                self.visit_expr(condition);
            }
        }
        for generator in generators.iter().skip(1) {
            self.visit_expr(&generator.iter);
        }
        self.scopes.pop();
    }
}
