// A local parameter has no exported name. An exported helper also needs
// its argument position to find an imported callback in the caller.
type LoaderScopes = FxHashMap<usize, Option<(String, usize)>>;

impl ImportCollector {
    fn add_formal_parameters(&mut self, params: &FormalParameters<'_>) {
        for (position, param) in params.items.iter().enumerate() {
            self.add_binding_names(&param.pattern);
            if param
                .pattern
                .get_binding_identifier()
                .is_some_and(|id| id.name == "require")
            {
                let scope = self.current_lexical_scope_id();
                let exported = self.current_function().filter(|name| {
                    self.exported_functions.contains(name) && param.initializer.is_none()
                });
                if let Some(scopes) = &mut self.created_requires.parameter_scopes {
                    scopes.insert(scope, exported.map(|name| (name, position)));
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
        if !is_require_callee(call.callee.get_inner_expression()) {
            for (position, arg) in call.arguments.iter().enumerate() {
                let Some(Expression::Identifier(id)) =
                    arg.as_expression().map(Expression::get_inner_expression)
                else {
                    continue;
                };
                let name = id.name.as_str();
                if (self.imported_bindings.contains(name)
                    || self.predeclared_imported_bindings.contains(name))
                    && !self.callee_shadows_import(name)
                {
                    self.namespace.facts.imported_arguments.push((
                        call.span.start,
                        position,
                        name.to_owned(),
                    ));
                }
            }
            return;
        }
        let Some(owner) = self
            .callee_binding_scope("require")
            .and_then(|id| scopes.get(&id))
        else {
            return;
        };
        let Some(path) = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(static_import_specifier)
        else {
            return;
        };
        if let Some((owner, position)) = owner {
            // The path belongs to the callback, which can live in another directory.
            self.namespace
                .facts
                .injected_paths
                .push((owner.clone(), *position, path));
            return;
        }
        let index = self.imports.len();
        self.push(&path, ImportKind::Require, call.span.start as usize);
        if let Some(import) = self.imports.get_mut(index) {
            import.runtime_reachable = true;
        }
    }
}
