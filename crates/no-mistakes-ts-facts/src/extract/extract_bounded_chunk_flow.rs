impl<'a> ChunkCalls<'_, 'a> {
    fn remember_binding(&mut self, binding: &oxc_ast::ast::VariableDeclarator<'a>) {
        let (Some(identifier), Some(init)) = (binding.id.get_binding_identifier(), &binding.init) else {
            return;
        };
        let name = identifier.name.as_str();
        let value = self.argument(init);
        if value == ChunkValue::Independent {
            return;
        }
        let mut tracked = self.alias_binding(init).cloned().unwrap_or(ChunkBinding {
            origin: identifier.span.start,
            declaration: identifier.span.start,
            aliases: FxHashSet::default(),
            contained: FxHashSet::default(),
            value,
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

    fn invalidate_references(&mut self, expression: &Expression<'_>, include_members: bool) {
        for name in cursor_plain_references(expression, include_members) {
            if let Some(binding) = self.values.get(name.as_str()) {
                self.invalidated.extend(binding.retained_origins(false));
            }
        }
    }

    fn read_only_map_result(&self, call: &CallExpression<'_>) -> Option<ChunkValue> {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let [argument] = call.arguments.as_slice() else {
            return None;
        };
        if call.optional || member.optional || member.property.name != "map" {
            return None;
        }
        let mapper = argument.as_expression()?;
        if !bounded_callback_hides_source(mapper) {
            return None;
        }
        if self.argument(&member.object) != ChunkValue::Batch {
            return None;
        }
        mapper_value(mapper, &self.collector.bounded_domains.value_binding_spans, &self.values)
    }

    fn visit_chunk_assignment(
        &mut self,
        assignment: &AssignmentExpression<'a>,
        statement_block: Option<oxc_span::Span>,
    ) {
        walk::walk_assignment_expression(self, assignment);
        self.track_mutable_assignment(assignment, statement_block);
        self.invalidate_references(&assignment.right, false);
    }
}

impl<'a> Visit<'a> for ChunkCalls<'_, 'a> {
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let mut hidden = Vec::new();
        for statement in &block.body {
            if let Statement::VariableDeclaration(decl) = statement {
                let function_scoped = decl.kind == VariableDeclarationKind::Var;
                for binding in &decl.declarations {
                    self.visit_variable_declarator(binding);
                    if !function_scoped {
                        for identifier in binding.id.get_binding_identifiers() {
                            let name = identifier.name.as_str();
                            hidden.push((name, self.values.remove(name), self.mutable_items.remove(name)));
                        }
                    }
                    if binding.id.get_binding_identifier().is_none() {
                        self.remember_chunk_destructuring(binding);
                    } else if decl.kind == VariableDeclarationKind::Const {
                        self.remember_binding(binding);
                    } else {
                        self.remember_mutable_item(binding, function_scoped, block.span.start);
                    }
                }
                continue;
            }
            if let Statement::ExpressionStatement(statement) = statement {
                if let Expression::AssignmentExpression(assignment) = &statement.expression {
                    self.visit_chunk_assignment(assignment, Some(block.span));
                    continue;
                }
            }
            self.visit_statement(statement);
        }
        for (name, value, mutable) in hidden.into_iter().rev() {
            self.values.remove(name);
            self.mutable_items.remove(name);
            self.values.extend(value.map(|binding| (name, binding)));
            self.mutable_items.extend(mutable.map(|declaration| (name, declaration)));
        }
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        self.visit_chunk_assignment(assignment, None);
    }

    fn visit_if_statement(&mut self, statement: &oxc_ast::ast::IfStatement<'a>) {
        self.visit_expression(&statement.test);
        if let Some(alternate) = &statement.alternate {
            let after_test = self.invalidated.clone();
            self.visit_statement(&statement.consequent);
            let after_consequent = std::mem::replace(&mut self.invalidated, after_test);
            self.visit_statement(alternate);
            self.invalidated.extend(after_consequent);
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
