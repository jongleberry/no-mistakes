impl ImportCollector {
    /// Parameters that the value flow leaves out: `...tasks`, the rest of a
    /// destructured object, and a computed key. Those of this function that it
    /// follows start at `first`.
    fn record_table_parameters(
        &mut self,
        params: &oxc_ast::ast::FormalParameters<'_>,
        owner: CallableId,
        first: usize,
    ) {
        if !self.collects_table_calls() {
            return;
        }
        let scope = self.current_lexical_scope_id();
        for param in &params.items {
            let pattern = match &param.pattern {
                BindingPattern::AssignmentPattern(assignment) => &assignment.left,
                other => other,
            };
            self.record_string_binding(pattern, param.type_annotation.as_deref(), false, None);
        }
        let left_out: Vec<_> = params
            .items
            .iter()
            .flat_map(|param| binding_names(&param.pattern))
            .filter(|name| {
                let followed = &self.value_flow.parameters[first..];
                !followed.iter().any(|param| param.name == *name)
            })
            .map(|name| (name, None))
            .collect();
        let rest = params.rest.iter().flat_map(|rest| {
            let list = binding_identifier_name(&rest.rest.argument).is_some();
            let place = list.then_some((owner, params.items.len()));
            binding_names(&rest.rest.argument)
                .into_iter()
                .map(move |name| (name, place))
        });
        self.table_calls
            .facts
            .other_parameters
            .entry(scope)
            .or_default()
            .extend(left_out.into_iter().chain(rest));
    }

    fn record_table_loop_pattern(&mut self, pattern: &BindingPattern<'_>) {
        let mut path = Vec::new();
        self.walk_loop_pattern(pattern, &mut path, true);
    }

    fn walk_loop_pattern(&mut self, pattern: &BindingPattern<'_>, path: &mut Vec<String>, valid: bool) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                if !path.is_empty() || !valid {
                    let name = id.name.as_str();
                    let scope = self
                        .callee_binding_scope(name)
                        .unwrap_or_else(|| self.current_lexical_scope_id());
                    self.table_calls
                        .facts
                        .loop_paths
                        .entry(scope)
                        .or_default()
                        .insert(name.to_string(), valid.then(|| path.clone()));
                }
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    let key = (!property.key.is_computed())
                        .then(|| crate::syntax_helpers::static_property_key_name(&property.key))
                        .flatten();
                    if let Some(key) = key {
                        path.push(key.to_string());
                        self.walk_loop_pattern(&property.value, path, valid);
                        path.pop();
                    } else {
                        self.walk_loop_pattern(&property.value, path, false);
                    }
                }
                if let Some(rest) = &object.rest {
                    self.walk_loop_pattern(&rest.argument, path, false);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for element in array.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                    self.walk_loop_pattern(element, path, valid);
                }
                if let Some(rest) = &array.rest {
                    self.walk_loop_pattern(&rest.argument, path, false);
                }
            }
            BindingPattern::AssignmentPattern(assignment) => {
                self.walk_loop_pattern(&assignment.left, path, false);
            }
        }
    }
}
