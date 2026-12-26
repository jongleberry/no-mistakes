// Expand only statically sized sequences. A starred target receives a
// list, so only the fixed prefix and suffix can bind individual helpers.
fn unpacked_values<'a>(expr: &'a Expr, values: &mut Vec<&'a Expr>) -> Option<()> {
    for element in super::exports::elements(expr)? {
        if let Expr::Starred(star) = element {
            unpacked_values(&star.value, values)?;
        } else {
            values.push(element);
        }
    }
    Some(())
}

impl<'a> BodyEffects<'a> {
    fn assignment(&mut self, target: &Expr, value: &'a Expr) {
        match value {
            Expr::If(branch) => {
                self.assignment(target, &branch.body);
                self.assignment(target, &branch.orelse);
                return;
            }
            Expr::BoolOp(op) => {
                for operand in &op.values {
                    self.assignment(target, operand);
                }
                return;
            }
            Expr::Named(named) => return self.assignment(target, &named.value),
            _ => {}
        }
        if let Some(targets) = super::exports::elements(target) {
            let mut values = Vec::new();
            if unpacked_values(value, &mut values).is_some() {
                self.unpack(targets, &values);
            }
            return;
        }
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

    fn unpack(&mut self, targets: &[Expr], values: &[&'a Expr]) {
        let star = targets.iter().position(|t| matches!(t, Expr::Starred(_)));
        let prefix = star.unwrap_or(targets.len());
        let suffix = star.map_or(0, |index| targets.len() - index - 1);
        if prefix + suffix > values.len() || (star.is_none() && prefix != values.len()) {
            return;
        }
        for (target, value) in targets
            .iter()
            .zip(values)
            .take(prefix)
            .chain(targets.iter().rev().zip(values.iter().rev()).take(suffix))
        {
            self.assignment(target, value);
        }
    }

    fn callback(&mut self, value: &'a Expr) {
        match value {
            Expr::Name(name) => {
                self.outer_calls.insert(name.id.to_string());
            }
            Expr::Lambda(lambda) => self.eager.push(EffectBody::Lambda(lambda)),
            _ => {}
        }
    }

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
        let mut targets = Self::default();
        for (index, generator) in generators.iter().enumerate() {
            if index > 0 {
                inner.visit_expr(&generator.iter);
            }
            if populated_iterable(&generator.iter) == Some(false) {
                return self.merge_comprehension(inner, &targets);
            }
            targets.visit_expr(&generator.target);
            let mut items = Vec::new();
            if unpacked_values(&generator.iter, &mut items).is_some() {
                for item in items {
                    targets.assignment(&generator.target, item);
                }
            }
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

    fn merge_comprehension(&mut self, mut inner: Self, targets: &Self) {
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
