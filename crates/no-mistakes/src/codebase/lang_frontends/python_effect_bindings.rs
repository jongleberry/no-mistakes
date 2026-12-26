impl<'a> BodyEffects<'a> {
    fn assignment(&mut self, target: &Expr, value: &'a Expr) {
        let Expr::Name(target) = target else { return };
        match value {
            Expr::Lambda(lambda) => self
                .nested
                .entry(target.id.to_string())
                .or_default()
                .push(EffectBody::Lambda(lambda)),
            Expr::Name(source) => {
                self.aliases
                    .entry(target.id.to_string())
                    .or_default()
                    .insert(source.id.to_string());
            }
            _ => {}
        }
    }
}

impl<'a> BodyEffects<'a> {
    fn record_call(&mut self, name: &str) {
        // A class body looks up names as it runs. Later declarations cannot
        // hide an outer helper in a preceding call, default or decorator.
        if self.class && !self.globals.contains(name) && !self.writes.contains(name) {
            self.outer_calls.insert(name.to_owned());
        } else {
            self.calls.insert(name.to_owned());
        }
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
        let mut targets = BTreeSet::new();
        for (index, generator) in generators.iter().enumerate() {
            if index > 0 {
                inner.visit_expr(&generator.iter);
            }
            if populated_iterable(&generator.iter) == Some(false) {
                return self.merge_comprehension(inner, &targets);
            }
            let mut target = Self::default();
            target.visit_expr(&generator.target);
            targets.extend(target.writes);
            inner.calls.extend(target.calls);
            for condition in &generator.ifs {
                inner.visit_expr(condition);
                if matches!(condition, Expr::BooleanLiteral(flag) if !flag.value) {
                    return self.merge_comprehension(inner, &targets);
                }
            }
        }
        for value in values {
            inner.visit_expr(value);
        }
        self.merge_comprehension(inner, &targets);
    }

    fn merge_comprehension(&mut self, inner: Self, targets: &BTreeSet<String>) {
        let calls = inner.calls.difference(targets).cloned();
        if self.class {
            self.outer_calls.extend(calls);
        } else {
            self.calls.extend(calls);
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
