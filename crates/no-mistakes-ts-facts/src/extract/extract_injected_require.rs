impl ImportCollector {
    fn add_formal_parameters(&mut self, params: &FormalParameters<'_>) {
        for param in &params.items {
            self.add_binding_names(&param.pattern);
            if param
                .pattern
                .get_binding_identifier()
                .is_some_and(|id| id.name == "require")
            {
                let scope = self.current_lexical_scope_id();
                if let Some(scopes) = &mut self.created_requires.parameter_scopes {
                    scopes.insert(scope);
                }
            }
        }
        if let Some(rest) = &params.rest {
            self.add_binding_names(&rest.rest.argument);
        }
        self.record_value_parameters(params);
    }

    // A test can inject a loader through a parameter, even via a replaced global.
    // A runner can invoke the callback without a statically visible call site.
    fn record_injected_require(&mut self, call: &CallExpression<'_>) {
        let Some(scopes) = &self.created_requires.parameter_scopes else {
            return;
        };
        if is_require_callee(call.callee.get_inner_expression())
            && self
                .callee_binding_scope("require")
                .is_some_and(|scope| scopes.contains(&scope))
        {
            if let Some(path) = call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .and_then(static_import_specifier)
            {
                let index = self.imports.len();
                self.push(&path, ImportKind::Require, call.span.start as usize);
                if let Some(import) = self.imports.get_mut(index) {
                    import.runtime_reachable = true;
                }
            }
        }
    }
}
