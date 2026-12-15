impl CursorGuards<'_> {
    fn visit_mapper(
        &mut self,
        callee: &Expression<'_>,
        params: &oxc_ast::ast::FormalParameters<'_>,
        visit_body: impl FnOnce(&mut Self),
    ) {
        self.visit_expression(callee);
        // Only captures can expose an outer array. Preserve escapes before this call.
        let outer = std::mem::take(&mut self.escaped);
        if self.chunk_source.is_some() {
            self.push_mapper_scope(params);
            visit_body(self);
            self.source_alias_scopes.pop();
        } else {
            visit_body(self);
        }
        restore_outer_escapes(&mut self.escaped, params, outer);
    }

    fn record_escape(&mut self, expression: &Expression<'_>) {
        // A chunk source read through ids[i] exposes the element alone.
        let names = if self.chunk_source.is_some() {
            let names = exposed_bindings(expression, true);
            self.note_escaped_names(&names);
            names
        } else {
            cursor_plain_references(expression, false)
        };
        self.escaped.extend(names);
    }

    fn note_escaped_names(&mut self, names: &FxHashSet<String>) {
        if self.chunk_source.is_some() {
            for name in names {
                if self.is_source(name) {
                    self.source_escaped = true;
                } else if !self.is_lexically_shadowed(name) {
                    self.unshadowed_uses.insert(name.clone());
                }
            }
        }
    }

    fn with_source_scope(&mut self, walk_inner: impl FnOnce(&mut Self)) {
        if self.chunk_source.is_some() {
            self.source_alias_scopes.push(FxHashMap::default());
            walk_inner(self);
            self.source_alias_scopes.pop();
        } else {
            walk_inner(self);
        }
    }

    fn is_source(&self, name: &str) -> bool {
        if let Some(&alias) = self
            .source_alias_scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
        {
            return alias;
        }
        self.chunk_source
            .is_some_and(|(collector, source)| collector.same_chunk_source(source, name))
    }

    fn push_mapper_scope(&mut self, params: &oxc_ast::ast::FormalParameters<'_>) {
        let mut scope = FxHashMap::default();
        for binding in params
            .items
            .iter()
            .flat_map(|param| param.pattern.get_binding_identifiers())
            .chain(
                params
                    .rest
                    .iter()
                    .flat_map(|rest| rest.rest.argument.get_binding_identifiers()),
            )
        {
            scope.insert(binding.name.to_string(), false);
        }
        self.source_alias_scopes.push(scope);
    }

    fn is_lexically_shadowed(&self, name: &str) -> bool {
        self.source_alias_scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            == Some(&false)
    }

    fn note_source_write(&mut self, target: &str) {
        let (root, property) = target
            .split_once('.')
            .map_or((target, None), |(root, property)| (root, Some(property)));
        if property.is_some_and(array_index_property) {
            return;
        }
        if self.is_source(root) {
            self.source_written = true;
        } else if !self.is_lexically_shadowed(root) {
            self.unshadowed_uses.insert(root.to_string());
        }
    }

    fn bind_source_alias(&mut self, name: String, is_source: bool) {
        if self.lexical_declaration {
            if let Some(scope) = self.source_alias_scopes.last_mut() {
                scope.insert(name, is_source);
            }
        } else if is_source {
            self.hoisted_var_sources.insert(name.clone());
            if let Some(scope) = self.source_alias_scopes.first_mut() {
                scope.insert(name, true);
            }
        }
    }

    fn shadow_lexical_pattern(&mut self, pattern: &BindingPattern<'_>) {
        if !self.lexical_declaration {
            return;
        }
        if let Some(scope) = self.source_alias_scopes.last_mut() {
            for binding in pattern.get_binding_identifiers() {
                scope.insert(binding.name.to_string(), false);
            }
        }
    }
}
