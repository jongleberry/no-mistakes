impl<'a> ChunkCalls<'_, 'a> {
    fn remember_mutable_item(&mut self, binding: &oxc_ast::ast::VariableDeclarator<'a>) -> Option<&'a str> {
        let identifier = binding.id.get_binding_identifier()?;
        let name = identifier.name.as_str();
        if let Some(init) = &binding.init {
            self.invalidate_references(init, false);
        }
        if self.guards.shadowed_bindings.contains(name) {
            return None;
        }
        self.mutable_items.insert(name, identifier.span.start);
        if binding.init.as_ref().is_some_and(|init| self.argument(init) == ChunkValue::PerItem) {
            self.mark_mutable_per_item(name, identifier.span.start);
        }
        Some(name)
    }

    fn track_mutable_assignment(&mut self, assignment: &AssignmentExpression<'a>) {
        let AssignmentTarget::AssignmentTargetIdentifier(identifier) = &assignment.left else {
            return;
        };
        let name = identifier.name.as_str();
        if let Some(&declaration) = self.mutable_items.get(name) {
            if self.argument(&assignment.right) == ChunkValue::PerItem {
                self.mark_mutable_per_item(name, declaration);
            }
        }
    }

    fn mark_mutable_per_item(&mut self, name: &'a str, declaration: u32) {
        self.values.insert(name, ChunkBinding {
            origin: name,
            declaration,
            aliases: FxHashSet::default(),
            contained: FxHashSet::default(),
            value: ChunkValue::PerItem,
            counter_snapshot: false,
        });
    }
}

impl<'a> ChunkCalls<'_, 'a> {
    fn remember_chunk_destructuring(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclarator<'a>,
        declared: &mut Vec<&'a str>,
    ) {
        let Some(init) = &declaration.init else {
            return;
        };
        if self.argument(init) == ChunkValue::Independent {
            return;
        }
        let mut contained = FxHashSet::default();
        self.retained_origins(init, false, &mut contained);
        for identifier in declaration.id.get_binding_identifiers() {
            let name = identifier.name.as_str();
            if !self.guards.shadowed_bindings.contains(name) {
                self.values.insert(
                    name,
                    ChunkBinding {
                        origin: name,
                        declaration: identifier.span.start,
                        aliases: FxHashSet::default(),
                        contained: contained.clone(),
                        value: ChunkValue::PerItem,
                        counter_snapshot: false,
                    },
                );
                declared.push(name);
            }
        }
    }
}
