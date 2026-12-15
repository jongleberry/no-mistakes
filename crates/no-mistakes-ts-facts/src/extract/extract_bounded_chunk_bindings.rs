include!("extract_bounded_chunk_resets.rs");
impl<'a> ChunkCalls<'_, 'a> {
    fn is_item_object(&self, name: &str) -> bool {
        self.mutable_items.get(name).and_then(|local| local.object_origin)
            .is_some_and(|origin| self.item_objects.contains(&origin))
    }

    fn aliases_enclosing(&self, expression: &Expression<'_>) -> bool {
        matches!(expression.get_inner_expression(), Expression::Identifier(id)
            if id.name != self.counter
                && self.mutable_items.get(id.name.as_str()).is_none_or(|local| local.aliases_enclosing))
    }

    fn remember_mutable_item(
        &mut self,
        binding: &oxc_ast::ast::VariableDeclarator<'a>,
        function_scoped: bool,
        block_start: Option<u32>,
    ) {
        let Some(identifier) = binding.id.get_binding_identifier() else {
            return;
        };
        let name = identifier.name.as_str();
        let aliases_enclosing = binding.init.as_ref().is_some_and(|init| self.aliases_enclosing(init));
        let local = *self.mutable_items.entry(name).or_insert(MutableChunkBinding {
            declaration: identifier.span.start,
            function_scoped,
            aliases_enclosing,
            object_origin: None,
        });
        let Some(init) = &binding.init else {
            return;
        };
        self.invalidate_references(init, false);
        self.record_mutable_item_value(
            name,
            local.declaration,
            init,
            function_scoped && block_start == Some(self.body_start),
        );
    }

    fn track_mutable_assignment(
        &mut self,
        assignment: &AssignmentExpression<'a>,
        statement_block: Option<oxc_span::Span>,
    ) {
        let Some((root, member_write)) = chunk_assignment_root(&assignment.left) else {
            self.invalidate_member_targets(&assignment.left);
            if matches!(
                assignment.left,
                AssignmentTarget::ArrayAssignmentTarget(_) | AssignmentTarget::ObjectAssignmentTarget(_)
            ) && self.argument(&assignment.right) != ChunkValue::Independent
            {
                extract_value_flow::root_targets::for_each_root(&assignment.left, |name, offset| {
                    self.mark_assigned_item(name, offset);
                });
            }
            return;
        };
        let name = root.name.as_str();
        let local = self.mutable_items.get(name).copied();
        if member_write {
            if let Some(binding) = self.values.get(name) {
                self.invalidated.extend(binding.retained_origins(false));
            }
            if self.argument(&assignment.right) == ChunkValue::PerItem {
                self.record_item_property_write(name, assignment.span.start, local);
            }
            return;
        }
        self.record_carry_edge(name, assignment, local);
        let definite_replacement = assignment.operator == oxc_ast::ast::AssignmentOperator::Assign
            && local.zip(statement_block).is_some_and(|(local, block)| {
                if local.function_scoped {
                    block.start == self.body_start
                } else {
                    block.start <= local.declaration && local.declaration < block.end
                }
            });
        self.record_mutable_item_value(
            name,
            assignment.span.start,
            &assignment.right,
            definite_replacement,
        );
    }

    fn record_item_property_write(&mut self, name: &'a str, offset: u32, local: Option<MutableChunkBinding>) {
        if local.is_some_and(|local| local.aliases_enclosing) {
            self.shared_item_write = true;
            return;
        }
        self.item_objects.extend(local.and_then(|local| local.object_origin));
        self.mark_assigned_item(name, offset);
    }

    fn record_mutable_item_value(
        &mut self,
        name: &'a str,
        declaration: u32,
        expression: &Expression<'_>,
        definite_replacement: bool,
    ) {
        let value = self.argument(expression);
        if value == ChunkValue::PerItem {
            self.mark_assigned_item(name, declaration);
        } else if value == ChunkValue::Independent && definite_replacement {
            if scalar_overwrite(expression) {
                self.values.remove(name);
            } else if literal_record(expression) {
                let mut reset = ChunkBinding::per_item(declaration);
                reset.declaration = self.mutable_items[name].declaration;
                reset.value = ChunkValue::Independent;
                self.values.insert(name, reset);
            }
        }
    }

    fn mark_assigned_item(&mut self, name: &'a str, offset: u32) {
        let local = self.mutable_items.get(name);
        let declaration = local.map_or(offset, |local| local.declaration);
        if local.is_none_or(|local| local.function_scoped) {
            self.carried_items.entry(name).or_insert(declaration);
        }
        self.values.insert(name, ChunkBinding::per_item(declaration));
    }
}

fn chunk_assignment_root<'a, 'b>(
    target: &'b AssignmentTarget<'a>,
) -> Option<(&'b IdentifierReference<'a>, bool)> {
    let mut object = match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => {
            return Some((identifier, false));
        }
        AssignmentTarget::StaticMemberExpression(member) => &member.object,
        AssignmentTarget::ComputedMemberExpression(member) => &member.object,
        _ => return None,
    };
    loop {
        let expression = object.get_inner_expression();
        if let Expression::Identifier(identifier) = expression {
            return Some((identifier, true));
        }
        object = expression.as_member_expression()?.object();
    }
}

impl<'a> ChunkCalls<'_, 'a> {
    fn remember_chunk_destructuring(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclarator<'a>,
        function_scoped: bool,
    ) {
        let identifiers = declaration.id.get_binding_identifiers();
        for identifier in &identifiers {
            self.mutable_items.entry(identifier.name.as_str()).or_insert(MutableChunkBinding {
                declaration: identifier.span.start,
                function_scoped,
                aliases_enclosing: false,
                object_origin: None,
            });
        }
        let Some(init) = &declaration.init else {
            return;
        };
        if self.argument(init) == ChunkValue::Independent {
            return;
        }
        let mut contained = FxHashSet::default();
        let elements = matches!(&declaration.id, BindingPattern::ArrayPattern(array)
            if array.rest.is_none() && array.elements.iter().all(|element|
                matches!(element.as_binding_pattern(), Some(BindingPattern::BindingIdentifier(_)))))
            && self.alias_binding(init).is_some_and(|binding| binding.scalar_elements)
            && self.argument(init) == ChunkValue::Batch;
        self.retained_origins(init, elements, &mut contained);
        for identifier in identifiers {
            let name = identifier.name.as_str();
            if function_scoped {
                self.carried_items.entry(name).or_insert(identifier.span.start);
            }
            self.values.insert(
                name,
                ChunkBinding {
                    origin: identifier.span.start,
                    declaration: identifier.span.start,
                    aliases: FxHashSet::default(),
                    contained: contained.clone(),
                    value: ChunkValue::PerItem,
                    scalar_elements: false,
                    counter_snapshot: false,
                },
            );
        }
    }
}
