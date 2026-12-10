impl<'a> ChunkCalls<'_, 'a> {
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
        let local = *self.mutable_items.entry(name).or_insert(MutableChunkBinding {
            declaration: identifier.span.start,
            function_scoped,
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
        let Some((name, member_write)) = chunk_assignment_root(&assignment.left) else {
            return;
        };
        let local = self.mutable_items.get(name).copied();
        let definite_replacement = !member_write
            && assignment.operator == oxc_ast::ast::AssignmentOperator::Assign
            && local.zip(statement_block).is_some_and(|(local, block)| {
                if local.function_scoped {
                    block.start == self.body_start
                } else {
                    block.start <= local.declaration && local.declaration < block.end
                }
            });
        self.record_mutable_item_value(
            name,
            local.map_or(assignment.span.start, |local| local.declaration),
            &assignment.right,
            definite_replacement,
        );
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
            self.mark_mutable_per_item(name, declaration);
        } else if value == ChunkValue::Independent
            && definite_replacement
            && scalar_overwrite(expression)
        {
            // Only a scalar replacement cannot acquire an item through a later property write.
            self.values.remove(name);
        }
    }

    fn mark_mutable_per_item(&mut self, name: &'a str, declaration: u32) {
        self.values.insert(name, ChunkBinding {
            origin: declaration,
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
            self.values.insert(
                name,
                ChunkBinding {
                    origin: identifier.span.start,
                    declaration: identifier.span.start,
                    aliases: FxHashSet::default(),
                    contained: contained.clone(),
                    value: ChunkValue::PerItem,
                    counter_snapshot: false,
                },
            );
        }
    }
}
