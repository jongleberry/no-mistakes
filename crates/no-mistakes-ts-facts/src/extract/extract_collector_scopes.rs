impl ImportCollector {
    fn is_exported_top_level_name(&self, name: &str) -> bool {
        self.export_depth > 0 || self.exported_functions.contains(name)
    }

    fn is_exported_top_level_type_name(&self, name: &str) -> bool {
        self.export_depth > 0 || self.later_exported_type_names.contains(name)
    }

    fn push_function_scope(&mut self, name: Option<String>, id: CallableId) {
        self.push_function_scope_for_binding(name, None, id);
    }

    fn push_function_scope_for_binding(
        &mut self,
        name: Option<String>,
        binding_scope: Option<usize>,
        id: CallableId,
    ) {
        if let Some(name) = name {
            let scope = self.callable_scope_name_for_binding(&name, binding_scope);
            self.known_function_scopes.insert(scope.clone());
            self.callable_scope_ids.insert((id, scope.clone()));
            if self.export_depth > 0 && self.function_stack.is_empty() {
                self.exported_functions.insert(scope.clone());
            }
            self.function_stack.push(scope);
            self.function_id_stack.push((id, false));
        }
        // Computed methods can lack a graph name and still own their bindings.
        self.var_scope_stack.push(self.local_stack.len());
        self.local_stack.push(fx_set());
        let lexical_scope_id = self.next_lexical_scope_id;
        self.lexical_scope_parents
            .insert(lexical_scope_id, self.lexical_scope_ids.last().copied());
        self.lexical_scope_ids.push(lexical_scope_id);
        self.next_lexical_scope_id += 1;
        self.type_local_stack.push(fx_set());
        self.type_parameter_stack.push(fx_set());
    }

    fn callable_scope_name(&self, name: &str) -> String {
        self.callable_scope_name_for_binding(name, None)
    }

    fn callable_scope_name_for_binding(&self, name: &str, _binding_scope: Option<usize>) -> String {
        let parent = self.function_stack.last();
        // Lexical identity is carried by `CallableId`; public callable names
        // stay source-level and must never expose collector implementation
        // counters such as `<scope:N>`.
        let name = name.to_string();
        parent
            .map(|parent| format!("{parent}/{name}"))
            .unwrap_or(name)
    }

    fn pop_function_scope(&mut self, pushed: bool) {
        if pushed {
            self.function_stack.pop();
            self.function_id_stack.pop();
        }
        self.var_scope_stack.pop();
        self.local_stack.pop();
        self.lexical_scope_ids.pop();
        self.type_local_stack.pop();
        self.type_parameter_stack.pop();
    }

    fn current_syntactic_caller(&self) -> Option<String> {
        self.syntactic_caller_stack.last().cloned()
    }

    fn current_function_id(&self) -> Option<CallableId> {
        self.function_id_stack.last().map(|(id, _)| *id)
    }

    fn callable_binding_id(&self, name: &str) -> Option<CallableId> {
        self.callable_binding_at(self.current_lexical_scope_id(), name)
    }

    fn push_syntactic_caller(&mut self, name: Option<String>) -> bool {
        if let Some(name) = name {
            self.syntactic_caller_stack.push(name);
            true
        } else {
            false
        }
    }

    fn pop_syntactic_caller(&mut self, pushed: bool) {
        if pushed {
            self.syntactic_caller_stack.pop();
        }
    }

    fn push_lexical_scope(&mut self) -> bool {
        if !self.local_stack.is_empty() {
            self.local_stack.push(fx_set());
            let lexical_scope_id = self.next_lexical_scope_id;
            self.lexical_scope_parents
                .insert(lexical_scope_id, self.lexical_scope_ids.last().copied());
            self.lexical_scope_ids.push(lexical_scope_id);
            self.next_lexical_scope_id += 1;
            self.type_local_stack.push(fx_set());
            self.type_parameter_stack.push(fx_set());
            true
        } else {
            false
        }
    }

    fn pop_lexical_scope(&mut self, pushed: bool) {
        if pushed {
            self.local_stack.pop();
            self.lexical_scope_ids.pop();
            self.type_local_stack.pop();
            self.type_parameter_stack.pop();
        }
    }
}
