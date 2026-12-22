impl Resolver {
    /// A method met again while it is being resolved proves nothing.
    fn resolve_class_method(
        &mut self,
        class_span: u32,
        is_static: bool,
        name: &str,
    ) -> ResolvedBinding {
        let key = (class_span, is_static, name.to_owned());
        if let Some(done) = self.class_methods.get(&key) {
            return done.clone();
        }
        if !self.visiting_methods.insert(key.clone()) {
            self.cycle_hit = true;
            return ResolvedBinding::Unrelated;
        }
        let prev_cycle = std::mem::replace(&mut self.cycle_hit, false);
        let result = self.compute_class_method(class_span, is_static, name);
        if self.cycle_hit {
            self.cyclic_methods.insert(key.clone());
        }
        self.cycle_hit |= prev_cycle;
        self.visiting_methods.remove(&key);
        self.class_methods.insert(key, result.clone());
        result
    }

    /// A method cached inside a cycle may have missed client evidence that a
    /// later method supplies, so retry the empty ones until none changes.
    fn settle_cyclic_methods(&mut self) {
        let mut keys: Vec<_> = self.cyclic_methods.drain().collect();
        keys.sort();
        let mut changed = true;
        while changed {
            changed = false;
            for key in &keys {
                if !matches!(self.class_methods.get(key), Some(ResolvedBinding::Unrelated)) {
                    continue;
                }
                self.class_methods.remove(key);
                let next = self.resolve_class_method(key.0, key.1, &key.2);
                changed |= !matches!(next, ResolvedBinding::Unrelated);
            }
        }
        self.cyclic_methods.clear();
    }

    fn compute_class_method(&mut self, class_span: u32, is_static: bool, name: &str) -> ResolvedBinding {
        let Some(cls) = self.data.classes.get(&class_span) else { return ResolvedBinding::Unrelated };
        let Some(decl) = cls.methods.get(&(is_static, name.to_owned())) else {
            return ResolvedBinding::Unrelated;
        };
        let (is_async, is_generator, flow_body, return_exprs, ret_hint) = (
            decl.is_async, decl.is_generator, decl.flow_body.clone(),
            decl.return_exprs.clone(), decl.return_type_hint.clone(),
        );
        if !is_generator && !self.data.has_eval_or_with {
            if let Some(stmts) = flow_body.as_deref() {
                if let Some((wrapper, promised)) = self.eval_factory_flow(stmts, is_async) {
                    return ResolvedBinding::Factory { wrapper, promised };
                }
            }
        }
        if self.hint_is_client(&ret_hint)
            || return_exprs.iter().any(|e| self.eval_ir(e).state != ClientValue::Unrelated)
        {
            ResolvedBinding::UnprovenFactory
        } else {
            ResolvedBinding::Unrelated
        }
    }
}
