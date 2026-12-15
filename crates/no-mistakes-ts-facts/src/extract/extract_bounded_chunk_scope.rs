type HiddenChunkBindings<'a> = Vec<(&'a str, Option<ChunkBinding>, Option<MutableChunkBinding>)>;

impl<'a> ChunkCalls<'_, 'a> {
    fn visit_chunk_block(&mut self, block: &BlockStatement<'a>) {
        let mut hidden = Vec::new();
        for statement in &block.body {
            self.hide_chunk_bindings(statement, &mut hidden);
            self.visit_chunk_statement(statement, Some(block.span));
        }
        self.restore_chunk_bindings(hidden);
    }

    fn visit_chunk_switch(&mut self, statement: &oxc_ast::ast::SwitchStatement<'a>) {
        self.visit_expression(&statement.discriminant);
        let mut hidden = Vec::new();
        for consequent in statement.cases.iter().flat_map(|case| &case.consequent) {
            self.hide_chunk_bindings(consequent, &mut hidden);
        }
        // Cases can be entered directly or through fallthrough. Retain possible
        // writes and escapes, but require a proof before entering or after leaving.
        let offsets_before_cases = self.offsets.len();
        for case in &statement.cases {
            if let Some(test) = &case.test {
                self.visit_expression(test);
            }
            for consequent in &case.consequent {
                self.visit_chunk_statement(consequent, None);
            }
        }
        self.offsets.truncate(offsets_before_cases);
        self.restore_chunk_bindings(hidden);
    }

    fn hide_chunk_bindings(&mut self, statement: &Statement<'a>, hidden: &mut HiddenChunkBindings<'a>) {
        let Statement::VariableDeclaration(declaration) = statement else {
            return;
        };
        if declaration.kind == VariableDeclarationKind::Var {
            return;
        }
        for binding in &declaration.declarations {
            for identifier in binding.id.get_binding_identifiers() {
                let name = identifier.name.as_str();
                hidden.push((name, self.values.remove(name), self.mutable_items.remove(name)));
            }
        }
    }

    fn restore_chunk_bindings(&mut self, hidden: HiddenChunkBindings<'a>) {
        for (name, value, mutable) in hidden.into_iter().rev() {
            self.values.remove(name);
            self.mutable_items.remove(name);
            self.values.extend(value.map(|binding| (name, binding)));
            self.mutable_items.extend(mutable.map(|declaration| (name, declaration)));
        }
    }

    fn visit_chunk_statement(&mut self, statement: &Statement<'a>, block: Option<oxc_span::Span>) {
        match statement {
            Statement::VariableDeclaration(declaration) => {
                let function_scoped = declaration.kind == VariableDeclarationKind::Var;
                for binding in &declaration.declarations {
                    self.visit_variable_declarator(binding);
                    if binding.id.get_binding_identifier().is_none() {
                        self.remember_chunk_destructuring(binding, function_scoped);
                    } else if declaration.kind == VariableDeclarationKind::Const {
                        self.remember_binding(binding);
                    } else {
                        self.remember_mutable_item(binding, function_scoped, block.map(|span| span.start));
                    }
                }
            }
            Statement::ExpressionStatement(statement) => {
                if let Expression::AssignmentExpression(assignment) = &statement.expression {
                    self.visit_chunk_assignment(assignment, block);
                } else {
                    self.visit_expression(&statement.expression);
                }
            }
            _ => self.visit_statement(statement),
        }
    }
}

impl<'a> ChunkCalls<'_, 'a> {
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
        mapper_value(mapper, self.collector, &self.values)
    }

    fn visit_chunk_assignment(
        &mut self,
        assignment: &AssignmentExpression<'a>,
        statement_block: Option<oxc_span::Span>,
    ) {
        walk::walk_assignment_expression(self, assignment);
        crate::hooks::record_work("ts_facts.chunk_assignments", 1);
        self.track_mutable_assignment(assignment, statement_block);
        self.invalidate_references(&assignment.right, false);
    }
}
