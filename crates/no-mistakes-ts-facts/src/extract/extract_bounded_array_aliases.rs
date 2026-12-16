include!("extract_bounded_chunk_sources.rs");

impl ImportCollector {
    fn record_fresh_array(&mut self, declarator: &VariableDeclarator<'_>) {
        if let Some(id) = declarator.id.get_binding_identifier() {
            let name = id.name.as_str();
            let value = BoundedValue::MutableArray(id.span.start);
            self.bounded_domains.values.entry(self.current_lexical_scope_id())
                .or_default().insert(name.to_string(), value);
        }
    }

    fn bounded_array(&self, name: &str, usage: u32) -> bool {
        // A closure can run after a later reassignment of its captured binding.
        if let Some(BoundedValue::MutableArray(binding)) = self.bounded_value(name) {
            let sources = &self.bounded_domains.sources;
            if sources.captured_writes.contains(&binding)
                || sources.owners.get(&binding).is_none_or(|body| Some(body) != sources.owners.get(&usage))
            {
                return false;
            }
        }
        self.known_array(name)
    }

    // A read in a nested helper preserves the outer binding even when the
    // captured value cannot prove that the helper itself batches its calls.
    fn known_array(&self, name: &str) -> bool {
        self.array_origin(name)
            .is_none_or(|origin| !self.bounded_domains.invalidated_arrays.contains(&origin))
            && matches!(
                self.bounded_value(name),
                Some(BoundedValue::Array { .. } | BoundedValue::FreshArray | BoundedValue::MutableArray(_)
                    | BoundedValue::Tuple | BoundedValue::Sequence)
            )
    }

    fn bounded_array_copy(&self, init: &Expression<'_>) -> bool {
        let Expression::CallExpression(call) = init.get_inner_expression() else {
            return false;
        };
        // The built-in toSorted returns a fresh ordinary array, even for a subclass.
        matches!(self.bounded_array_method(call), Some((name, "toSorted")) if self.bounded_array(name, call.span.start))
    }

    fn bounded_array_method<'a>(&self, call: &'a CallExpression<'_>) -> Option<(&'a str, &'a str)> {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let Expression::Identifier(receiver) = &member.object else {
            return None;
        };
        let name = receiver.name.as_str();
        (!call.optional && !member.optional && self.known_array(name))
            .then_some((name, member.property.name.as_str()))
    }

    fn array_origin(&self, name: &str) -> Option<u32> {
        let (scope, _) = self.bounded_value_binding(name)?;
        self.bounded_domains
            .array_origins
            .get(&scope)?
            .get(name)
            .copied()
    }

    fn record_bounded_array_alias(&mut self, name: &str, init: &Expression<'_>) -> bool {
        let Expression::Identifier(source) = crate::syntax_helpers::unwrap_ts_wrappers(init) else {
            return false;
        };
        let source_name = source.name.as_str();
        // Aliasing a fixed tuple still escapes its closed iteration domain.
        let Some((source_scope, BoundedValue::Array { .. } | BoundedValue::FreshArray | BoundedValue::MutableArray(_))) =
            self.bounded_value_binding(source_name)
        else {
            return false;
        };
        if !self.bounded_array(source_name, source.span.start) {
            return false;
        }
        let origin = *self
            .bounded_domains
            .array_origins
            .entry(source_scope)
            .or_default()
            .entry(source_name.to_string())
            .or_insert(source.span.start);
        self.bounded_domains
            .array_origins
            .entry(self.current_lexical_scope_id())
            .or_default()
            .insert(name.to_string(), origin);
        true
    }

    fn same_chunk_source(&self, array: &str, root: &str) -> bool {
        root == array
            || self
                .array_origin(array)
                .is_some_and(|origin| self.array_origin(root) == Some(origin))
    }

    fn slice_source_written(&self, guards: &CursorGuards<'_>) -> bool {
        guards.source_written
            || guards.source_escaped
            || guards
                .hoisted_var_sources
                .iter()
                .any(|name| guards.unshadowed_uses.contains(name))
    }
}

impl CursorGuards<'_> {
    fn record_chunk_declaration(&mut self, declaration: &oxc_ast::ast::VariableDeclarator<'_>) {
        let Some(init) = declaration.init.as_ref().map(Expression::get_inner_expression) else {
            self.shadow_lexical_pattern(&declaration.id);
            return;
        };
        let Expression::Identifier(id) = init else {
            // A container can expose the original array through a later property read.
            if matches!(init, Expression::ObjectExpression(_) | Expression::ArrayExpression(_))
                || chunk_alternatives(init).is_some()
            {
                self.record_escape(init);
            }
            self.shadow_lexical_pattern(&declaration.id);
            return;
        };
        if self.is_source(id.name.as_str()) {
            // Array destructuring takes elements. A local alias still exposes
            // the original array if it is later passed to a helper or written.
            if matches!(&declaration.id, BindingPattern::ArrayPattern(_)) {
                self.shadow_lexical_pattern(&declaration.id);
                return;
            }
            if let Some(name) = binding_identifier_name(&declaration.id) {
                self.bind_source_alias(name.to_owned(), true);
                return;
            }
            self.source_escaped = true;
        }
        self.escaped.insert(id.name.to_string());
        if !self.is_lexically_shadowed(id.name.as_str()) {
            self.unshadowed_uses.insert(id.name.to_string());
        }
        self.shadow_lexical_pattern(&declaration.id);
    }

    // Return whether the callback can be walked under its own parameter bindings.
    fn record_chunk_receiver(
        &mut self,
        member: &oxc_ast::ast::MemberExpression<'_>,
        call: &CallExpression<'_>,
    ) -> bool {
        let method = member.static_property_name().and_then(|name| name.as_str());
        if let Expression::Identifier(id) = member.object().get_inner_expression() {
            let name = id.name.as_str();
            let source = self.is_source(name);
            // A pending capture only matters if it later binds to the source.
            // Its read-only methods still visit every argument for escapes.
            if matches!(method, Some("slice" | "includes" | "join" | "indexOf" | "lastIndexOf" | "at"))
                && (source || matches!(self.chunk_binding(name), Some(ChunkSourceBinding::Pending { .. })))
            {
                return false;
            }
            if source && matches!(method, Some("some" | "filter" | "every" | "find" | "findIndex" | "map"))
                && matches!(call.arguments.as_slice(), [arg] if arg.as_expression().is_some_and(bounded_callback_hides_source))
            {
                return true;
            }
        }
        self.record_escape(member.object());
        method == Some("map")
    }
}

include!("extract_bounded_source_scopes.rs");
