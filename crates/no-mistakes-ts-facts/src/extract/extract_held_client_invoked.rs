impl WriteVisitor {
    fn scoped(&mut self, locals: Vec<&str>, visit: impl FnOnce(&mut Self)) {
        let start = self.names.len();
        visit(self);
        if !locals.is_empty() {
            let writes = self.names.split_off(start);
            self.names
                .extend(writes.into_iter().filter(|n| !locals.contains(&n.as_str())));
        }
    }

    // Call arguments have already run in the caller. Only writes from the
    // invoked body that escape its local bindings can change caller aliases.
    fn iife_writes<'a>(
        &mut self,
        call: &CallExpression<'a>,
        params: &FormalParameters<'a>,
        body: Option<&FunctionBody<'a>>,
        expression: Option<&Expression<'a>>,
        name: Option<&str>,
    ) {
        let mut nested = Self::default();
        let mut locals = crate::fx::FxHashSet::default();
        locals.extend(name);
        for id in params
            .items
            .iter()
            .flat_map(|p| p.pattern.get_binding_identifiers())
            .chain(
                params
                    .rest
                    .iter()
                    .flat_map(|p| p.rest.argument.get_binding_identifiers()),
            )
        {
            locals.insert(id.name.as_str());
        }
        // Parameter defaults see parameter bindings but not body declarations.
        let mut args = call
            .arguments
            .iter()
            .map_while(|arg| arg.as_expression())
            .fuse();
        for param in &params.items {
            nested.visit_binding_pattern(&param.pattern);
            let supplied = args
                .next()
                .is_some_and(|arg| unwrap_ts_wrappers(arg).is_literal());
            if let Some(default) = param.initializer.as_ref().filter(|_| !supplied) {
                nested.visit_expression(default);
            }
        }
        self.names.extend(
            nested
                .names
                .drain(..)
                .filter(|n| !locals.contains(n.as_str())),
        );
        if let Some(body) = body {
            locals.extend(super::extract_held_client_flow::statement_locals(
                &body.statements,
            ));
            walk::walk_function_body(&mut nested, body);
            locals.extend(nested.hoisted.iter().map(String::as_str));
        } else if let Some(expression) = expression {
            nested.visit_expression(expression);
        }
        self.names.extend(
            nested
                .names
                .into_iter()
                .filter(|name| !locals.contains(name.as_str())),
        );
    }
}
