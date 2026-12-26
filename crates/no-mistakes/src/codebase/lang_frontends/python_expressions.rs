impl Reader<'_> {
    fn expression(&mut self, expr: &Expr) {
        match expr {
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    self.visit_parameters(params);
                }
                self.scopes.push(Scope::default());
                if let Some(params) = &lambda.parameters {
                    for param in params {
                        self.bind(param.name().as_str(), None);
                    }
                }
                self.visit_expr(&lambda.body);
                self.scopes.pop();
                return;
            }
            Expr::ListComp(list) => return self.comprehension(&list.generators, [&*list.elt]),
            Expr::SetComp(set) => return self.comprehension(&set.generators, [&*set.elt]),
            Expr::Generator(gen) => return self.comprehension(&gen.generators, [&*gen.elt]),
            Expr::DictComp(dict) => {
                let values = dict.key.as_deref().into_iter().chain([&*dict.value]);
                return self.comprehension(&dict.generators, values);
            }
            Expr::Name(name) if name.ctx.is_store() => self.bind(name.id.as_str(), None),
            Expr::Name(name) if name.ctx.is_load() && !self.file.stars.is_empty() => {
                if self.lookup(name.id.as_str()).is_none() {
                    self.file.record(
                        (String::new(), name.id.to_string()),
                        name.start().to_usize(),
                    );
                }
            }
            Expr::Attribute(attr) => self.attribute(attr),
            _ => {}
        }
        ruff_python_ast::visitor::walk_expr(self, expr);
    }

    fn comprehension<'a>(
        &mut self,
        generators: &[ruff_python_ast::Comprehension],
        values: impl IntoIterator<Item = &'a Expr>,
    ) {
        // Python evaluates only the outer iterable in the enclosing scope.
        for (i, generator) in generators.iter().enumerate() {
            self.visit_expr(&generator.iter);
            if i == 0 {
                self.scopes.push(Scope::default());
            }
            self.visit_expr(&generator.target);
            for condition in &generator.ifs {
                self.visit_expr(condition);
            }
        }
        for value in values {
            self.visit_expr(value);
        }
        self.scopes.pop();
    }

    fn attribute(&mut self, attr: &ruff_python_ast::ExprAttribute) {
        let mut base = attr.value.as_ref();
        let mut parts = Vec::new();
        while let Expr::Attribute(part) = base {
            parts.push(part.attr.as_str());
            base = &part.value;
        }
        let Expr::Name(name) = base else { return };
        let Some(Some(root)) = self.lookup(name.id.as_str()) else {
            return;
        };
        parts.reverse();
        let mut module = root.clone();
        for part in parts {
            module.push('.');
            module.push_str(part);
        }
        self.file.record(
            (module, attr.attr.to_string()),
            attr.attr.start().to_usize(),
        );
    }
}
