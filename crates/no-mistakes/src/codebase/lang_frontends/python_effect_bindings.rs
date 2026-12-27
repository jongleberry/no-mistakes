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
    fn assignment(&mut self, target: &'a Expr, value: &'a Expr) {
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
                .push(EffectBody::Lambda(lambda, Some(target.id.as_str()), None)),
            Expr::Name(source) => {
                self.aliases
                    .entry(target.id.to_string())
                    .or_default()
                    .insert(source.id.to_string());
            }
            _ => {}
        }
    }

    fn unpack(&mut self, targets: &'a [Expr], values: &[&'a Expr]) {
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
            Expr::Lambda(lambda) => self.eager.push(EffectBody::Lambda(lambda, None, None)),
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

    fn iteration_targets(&mut self, target: &'a Expr, iter: &'a Expr) {
        if let Expr::Generator(generator) = iter {
            self.comprehension(&generator.generators, [&*generator.elt]);
            return;
        }
        let mut items = Vec::new();
        if unpacked_values(iter, &mut items).is_some() {
            for item in items {
                self.assignment(target, item);
            }
        }
    }
}
