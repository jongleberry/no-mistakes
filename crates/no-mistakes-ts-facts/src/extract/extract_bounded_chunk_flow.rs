include!("extract_bounded_chunk_carries.rs");
include!("extract_bounded_chunk_branches.rs");

impl<'a> ChunkCalls<'_, 'a> {
    fn batch_offsets(mut self, body: &Statement<'a>) -> Vec<u32> {
        loop {
            let known = self.carried_items.len();
            self.visit_statement(body);
            if self.shared_item_write {
                // Another name outside the loop can read the same object.
                return Vec::new();
            }
            if self.offsets.is_empty() || self.carried_items.len() == known {
                return self.offsets;
            }
            self.propagate_carries();
            // An enclosing binding or a var can still hold an item at the next
            // loop entry. Replay with those bindings until they stop growing.
            self.offsets.clear();
            self.invalidated = ChunkInvalidations::default();
            self.item_objects.clear();
            self.mutable_items.clear();
            self.values.clear();
            self.values.extend(
                self.carried_items.iter().map(|(&name, &declaration)| {
                    (name, ChunkBinding::per_item(declaration))
                }),
            );
        }
    }

    fn remember_binding(&mut self, binding: &oxc_ast::ast::VariableDeclarator<'a>) {
        let (Some(identifier), Some(init)) = (binding.id.get_binding_identifier(), &binding.init) else {
            return;
        };
        let name = identifier.name.as_str();
        let object_origin = match init.get_inner_expression() {
            Expression::ObjectExpression(_) => Some(identifier.span.start),
            Expression::Identifier(id) => {
                self.mutable_items.get(id.name.as_str()).and_then(|local| local.object_origin)
            }
            _ => None,
        };
        self.mutable_items.insert(name, MutableChunkBinding {
            declaration: identifier.span.start,
            function_scoped: false,
            aliases_enclosing: self.aliases_enclosing(init),
            object_origin,
        });
        let value = self.argument(init);
        if value == ChunkValue::Independent && self.alias_binding(init).is_none() {
            return;
        }
        let mut tracked = self.alias_binding(init).cloned().unwrap_or(ChunkBinding {
            origin: identifier.span.start,
            declaration: identifier.span.start,
            aliases: FxHashSet::default(),
            contained: FxHashSet::default(),
            value,
            scalar_elements: matches!(self.collector.bounded_value(self.array),
                Some(BoundedValue::Array { scalar_elements: true }))
                && matches!(init.get_inner_expression(), Expression::CallExpression(call)
                    if matches!(&call.callee, Expression::StaticMemberExpression(member)
                        if self.is_slice(call, member))),
            counter_snapshot: matches!(crate::syntax_helpers::unwrap_ts_wrappers(init),
                Expression::Identifier(id) if id.name == self.counter),
        });
        tracked.value = value;
        tracked.declaration = identifier.span.start;
        match crate::syntax_helpers::unwrap_ts_wrappers(init) {
            Expression::ConditionalExpression(_) | Expression::LogicalExpression(_) => {
                self.alternative_alias_origins(init, &mut tracked.aliases);
                self.retained_origins(init, true, &mut tracked.contained);
            }
            Expression::ArrayExpression(_) | Expression::ObjectExpression(_)
                | Expression::TaggedTemplateExpression(_) =>
            {
                self.retained_origins(init, false, &mut tracked.contained);
            }
            member if member.as_member_expression().is_some() => {
                self.retained_origins(init, false, &mut tracked.contained);
            }
            _ => {}
        }
        if self.written_roots.contains(name) {
            self.invalidated.extend(tracked.retained_origins(false));
        }
        self.values.insert(name, tracked);
    }

    fn alias_binding(&self, expression: &Expression<'_>) -> Option<&ChunkBinding> {
        let Expression::Identifier(id) = crate::syntax_helpers::unwrap_ts_wrappers(expression) else {
            return None;
        };
        self.values.get(id.name.as_str())
    }
}

impl<'a> Visit<'a> for ChunkCalls<'_, 'a> {
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.visit_chunk_block(block);
    }

    fn visit_switch_statement(&mut self, statement: &oxc_ast::ast::SwitchStatement<'a>) {
        self.visit_chunk_switch(statement);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        self.visit_chunk_assignment(assignment, None);
    }

    // A missing property can select an item even when the RHS is an empty literal.
    fn visit_assignment_target_with_default(
        &mut self,
        target: &oxc_ast::ast::AssignmentTargetWithDefault<'a>,
    ) {
        walk::walk_assignment_target_with_default(self, target);
        if self.argument(&target.init) != ChunkValue::Independent {
            if matches!(target.binding, AssignmentTarget::AssignmentTargetIdentifier(_)) {
                self.invalidate_default(&target.init);
            } else {
                // Root tracking skips member writes, so retain the conservative escape.
                self.invalidate_references(&target.init, true);
            }
            extract_value_flow::root_targets::for_each_root(&target.binding, |name, offset| {
                self.mark_assigned_item(name, offset);
            });
        }
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &oxc_ast::ast::AssignmentTargetPropertyIdentifier<'a>,
    ) {
        walk::walk_assignment_target_property_identifier(self, property);
        if let Some(init) = &property.init {
            if self.argument(init) != ChunkValue::Independent {
                self.invalidate_default(init);
                self.mark_assigned_item(property.binding.name.as_str(), property.binding.span.start);
            }
        }
    }

    fn visit_conditional_expression(&mut self, expr: &oxc_ast::ast::ConditionalExpression<'a>) {
        self.visit_expression(&expr.test);
        self.alternatives(
            |arm| arm.visit_expression(&expr.consequent),
            |arm| arm.visit_expression(&expr.alternate),
        );
    }

    fn visit_if_statement(&mut self, statement: &oxc_ast::ast::IfStatement<'a>) {
        self.visit_expression(&statement.test);
        if let Some(alternate) = &statement.alternate {
            self.alternatives(
                |arm| arm.visit_statement(&statement.consequent),
                |arm| arm.visit_statement(alternate),
            );
        } else {
            self.visit_statement(&statement.consequent);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        // Evaluate nested arguments first so writes inside them invalidate the outer proof.
        walk::walk_call_expression(self, call);
        let shape = call.arguments.iter().map(|arg| match arg {
            Argument::SpreadElement(spread) => self.spread(&spread.argument),
            _ => arg.as_expression().map_or(ChunkValue::PerItem, |arg| self.argument(arg)),
        }).max();
        if matches!(shape, Some(ChunkValue::Batch | ChunkValue::ContainsBatch))
            && !cursor_plain_references(&call.callee, true).contains(self.counter)
        {
            self.offsets.push(call.span.start);
        }
        if !self.values.is_empty() && self.read_only_map_result(call).is_none() {
            if !self.is_batch_slice_copy(call) {
                self.invalidate_references(&call.callee, true);
            }
            let mut escaped = FxHashSet::default();
            for argument in &call.arguments {
                match argument {
                    Argument::SpreadElement(spread) => {
                        self.retained_origins(&spread.argument, true, &mut escaped);
                    }
                    _ => {
                        if let Some(expression) = argument.as_expression() {
                            self.retained_origins(expression, false, &mut escaped);
                        }
                    }
                }
            }
            self.invalidated.extend(escaped);
        }
    }

    // The mapper executes per element even when its result supplies a whole batch.
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}
}
