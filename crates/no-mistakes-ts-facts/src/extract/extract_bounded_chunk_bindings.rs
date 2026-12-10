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

    fn track_mutable_assignment(
        &mut self,
        assignment: &AssignmentExpression<'a>,
        statement_block: Option<oxc_span::Span>,
    ) {
        let Some((name, member_write)) = chunk_assignment_root(&assignment.left) else {
            return;
        };
        let value = self.argument(&assignment.right);
        let local_declaration = self.mutable_items.get(name).copied();
        if value == ChunkValue::PerItem {
            let declaration = local_declaration.unwrap_or(assignment.span.start);
            self.mark_mutable_per_item(name, declaration);
        } else if !member_write
            && value == ChunkValue::Independent
            && assignment.operator == oxc_ast::ast::AssignmentOperator::Assign
            && local_declaration.zip(statement_block).is_some_and(|(declaration, block)| {
                block.start <= declaration && declaration < block.end
            })
            && scalar_overwrite(&assignment.right)
        {
            // Only a scalar replacement cannot acquire an item through a later property write.
            self.values.remove(name);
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

fn chunk_assignment_root<'a>(target: &AssignmentTarget<'a>) -> Option<(&'a str, bool)> {
    let mut object = match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => {
            return Some((identifier.name.as_str(), false));
        }
        AssignmentTarget::StaticMemberExpression(member) => &member.object,
        AssignmentTarget::ComputedMemberExpression(member) => &member.object,
        _ => return None,
    };
    loop {
        let expression = object.get_inner_expression();
        if let Expression::Identifier(identifier) = expression {
            return Some((identifier.name.as_str(), true));
        }
        object = expression.as_member_expression()?.object();
    }
}

fn scalar_overwrite(expression: &Expression<'_>) -> bool {
    let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
    (expression.is_literal() && !matches!(expression, Expression::RegExpLiteral(_)))
        || expression.is_no_substitution_template()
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
