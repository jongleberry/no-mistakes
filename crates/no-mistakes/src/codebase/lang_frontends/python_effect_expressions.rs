impl<'a> BodyEffects<'a> {
    fn expression(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) if !name.ctx.is_load() => {
                self.writes.insert(name.id.to_string());
            }
            Expr::Named(named) => self.assignment(&named.target, &named.value),
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    self.visit_parameters(params);
                }
                return;
            }
            Expr::ListComp(list) => return self.comprehension(&list.generators, [&*list.elt]),
            Expr::SetComp(set) => return self.comprehension(&set.generators, [&*set.elt]),
            Expr::DictComp(dict) => {
                let values = dict.key.as_deref().into_iter().chain([&*dict.value]);
                return self.comprehension(&dict.generators, values);
            }
            Expr::Generator(generator) => {
                self.visit_expr(&generator.generators[0].iter);
                return;
            }
            Expr::Call(call) => {
                if let Expr::Lambda(lambda) = &*call.func {
                    self.eager
                        .push(EffectBody::Lambda(lambda, None, Some(&call.arguments)));
                }
                if let Expr::Name(name) = &*call.func {
                    self.arguments
                        .entry(name.id.to_string())
                        .or_default()
                        .push(&call.arguments);
                    self.record_call(name.id.as_str());
                }
            }
            _ => {}
        }
        ruff_python_ast::visitor::walk_expr(self, expr);
    }

    fn comprehension(
        &mut self,
        generators: &'a [ruff_python_ast::Comprehension],
        values: impl IntoIterator<Item = &'a Expr>,
    ) {
        // Only the first iterable runs in the enclosing namespace. Targets
        // bind in the comprehension; assignment expressions still bind outside.
        self.visit_expr(&generators[0].iter);
        let mut inner = Self {
            postponed: self.postponed,
            ..Self::default()
        };
        let mut targets = Self::default();
        for (index, generator) in generators.iter().enumerate() {
            if index > 0 {
                inner.visit_expr(&generator.iter);
            }
            if populated_iterable(&generator.iter) == Some(false) {
                return self.merge_comprehension(inner, targets);
            }
            targets.visit_expr(&generator.target);
            targets.iteration_targets(&generator.target, &generator.iter);
            for condition in &generator.ifs {
                inner.visit_expr(condition);
                if matches!(condition, Expr::BooleanLiteral(flag) if !flag.value) {
                    return self.merge_comprehension(inner, targets);
                }
            }
        }
        for value in values {
            inner.visit_expr(value);
        }
        self.merge_comprehension(inner, targets);
    }

    fn merge_comprehension(&mut self, mut inner: Self, targets: Self) {
        inner.calls.extend(targets.calls.iter().cloned());
        let mut calls: BTreeSet<_> = inner.calls.difference(&targets.writes).cloned().collect();
        for name in inner.calls.intersection(&targets.writes) {
            calls.extend(targets.aliases.get(name).into_iter().flatten().cloned());
            self.eager
                .extend(targets.nested.get(name).into_iter().flatten().copied());
        }
        if self.class {
            self.outer_calls.extend(calls);
        } else {
            self.calls.extend(calls);
        }
        for (name, args) in inner.arguments.into_iter().chain(targets.arguments) {
            self.arguments.entry(name).or_default().extend(args);
        }
        self.eager.extend(inner.eager);
        self.writes.extend(inner.writes);
        // A comprehension may not run, and an earlier call can still see
        // a previous binding of the same name.
        for (name, values) in inner.aliases {
            self.aliases.entry(name).or_default().extend(values);
        }
        for (name, targets) in inner.nested {
            self.nested.entry(name).or_default().extend(targets);
        }
    }
}
