#[derive(Default)]
struct CursorGuards<'c> {
    bindings: FxHashSet<String>,
    shadowed_bindings: FxHashSet<String>,
    writes: FxHashMap<String, Vec<u32>>,
    ordered_member_writes: FxHashSet<u32>,
    opaque: bool,
    chunk_source: Option<(&'c ImportCollector, &'c str)>,
    chunk_mapper: bool,
    source_alias_scopes: Vec<FxHashMap<String, bool>>,
    hoisted_var_sources: FxHashSet<String>,
    unshadowed_uses: FxHashSet<String>,
    lexical_declaration: bool,
    source_written: bool,
    source_escaped: bool,
    chunk_tags: FxHashSet<String>,
    escaped: FxHashSet<String>,
}

impl<'a> Visit<'a> for CursorGuards<'_> {
    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        self.with_source_scope(|guards| walk::walk_block_statement(guards, block));
    }

    fn visit_switch_statement(&mut self, switch: &oxc_ast::ast::SwitchStatement<'a>) {
        if self.chunk_source.is_some() {
            self.visit_expression(&switch.discriminant);
            self.with_source_scope(|guards| {
                for case in &switch.cases {
                    guards.visit_switch_case(case);
                }
            });
        } else {
            walk::walk_switch_statement(self, switch);
        }
    }

    fn visit_variable_declaration(&mut self, declaration: &oxc_ast::ast::VariableDeclaration<'a>) {
        let previous = self.lexical_declaration;
        self.lexical_declaration = declaration.kind != VariableDeclarationKind::Var;
        walk::walk_variable_declaration(self, declaration);
        self.lexical_declaration = previous;
    }

    fn visit_variable_declarator(&mut self, declaration: &oxc_ast::ast::VariableDeclarator<'a>) {
        if self.chunk_source.is_some() {
            self.record_chunk_declaration(declaration);
        }
        walk::walk_variable_declarator(self, declaration);
    }

    fn visit_binding_identifier(&mut self, identifier: &oxc_ast::ast::BindingIdentifier<'a>) {
        if self.chunk_mapper {
            return;
        }
        if !self.bindings.insert(identifier.name.to_string()) && self.chunk_source.is_some() {
            self.shadowed_bindings.insert(identifier.name.to_string());
        }
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        // Only defer writes the ordered visitor will actually see. Destructuring
        // targets and writes inside mapper bodies keep the loop-wide guard.
        if self.chunk_source.is_some() && !self.chunk_mapper
            && matches!(chunk_assignment_root(&assignment.left), Some((_, true)))
        {
            self.ordered_member_writes.insert(assignment.span.start);
        }
        for (name, _, _) in extract_value_flow::write_targets::targets(&assignment.left) {
            if self.chunk_source.is_some() {
                self.note_source_write(&name);
            }
            self.writes
                .entry(name)
                .or_default()
                .push(assignment.span.start);
        }
        self.record_escape(&assignment.right);
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_update_expression(&mut self, update: &oxc_ast::ast::UpdateExpression<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) =
            &update.argument
        {
            if self.chunk_source.is_some() {
                self.note_source_write(id.name.as_str());
            }
            self.writes
                .entry(id.name.to_string())
                .or_default()
                .push(update.span.start);
        } else {
            self.opaque = true;
        }
        walk::walk_update_expression(self, update);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.opaque |= simple_callee_name(&call.callee).as_deref() == Some("eval");
        let inline_callback = match (self.chunk_source, call.callee.as_member_expression()) {
            (Some(_), Some(member)) => self.record_chunk_receiver(member, call),
            _ => {
                let names = cursor_plain_references(&call.callee, true);
                self.note_escaped_names(&names);
                self.escaped.extend(names);
                false
            }
        };
        for argument in &call.arguments {
            if let Some(expression) = argument.as_expression() {
                self.record_escape(expression);
            } else if let (true, Argument::SpreadElement(spread)) =
                (self.chunk_source.is_some(), argument)
            {
                // A direct spread exposes elements, while ...[ids] passes ids itself.
                if !direct_spread(spread) {
                    self.record_escape(&spread.argument);
                }
            } else {
                self.opaque = true;
            }
        }
        let previous_mapper = self.chunk_mapper;
        self.chunk_mapper |= inline_callback;
        match (inline_callback, call.arguments.as_slice()) {
            (true, [Argument::ArrowFunctionExpression(mapper)]) => {
                self.visit_mapper(&call.callee, &mapper.params, |guards| {
                    walk::walk_arrow_function_expression(guards, mapper);
                });
            }
            (true, [Argument::FunctionExpression(mapper)]) => {
                self.visit_mapper(&call.callee, &mapper.params, |guards| {
                    walk::walk_function(guards, mapper, oxc_syntax::scope::ScopeFlags::Function);
                });
            }
            _ => walk::walk_call_expression(self, call),
        }
        self.chunk_mapper = previous_mapper;
    }
    fn visit_throw_statement(&mut self, statement: &oxc_ast::ast::ThrowStatement<'a>) {
        // The built-in Error receives no references and the mapper exits.
        if let (true, Some((collector, _)), Expression::NewExpression(new)) =
            (self.chunk_mapper, self.chunk_source, &statement.argument)
        {
            if matches!(&new.callee, Expression::Identifier(id) if id.name == "Error"
                && !collector.bounded_domains.value_binding_spans.contains_key(&id.span.start))
                && matches!(new.arguments.as_slice(), [Argument::StringLiteral(_)])
            {
                return;
            }
        }
        walk::walk_throw_statement(self, statement);
    }

    fn visit_new_expression(&mut self, _: &NewExpression<'a>) {
        self.opaque = true;
    }
    fn visit_unary_expression(&mut self, expression: &oxc_ast::ast::UnaryExpression<'a>) {
        if expression.operator == oxc_ast::ast::UnaryOperator::Delete {
            self.opaque = true;
        }
        walk::walk_unary_expression(self, expression);
    }
    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        if let (true, Expression::Identifier(tag)) = (self.chunk_source.is_some(), &tagged.tag) {
            self.chunk_tags.insert(tag.name.to_string());
            for expression in &tagged.quasi.expressions {
                self.record_escape(expression);
                self.visit_expression(expression);
            }
        } else {
            self.opaque = true;
        }
    }
    fn visit_for_statement(&mut self, _: &oxc_ast::ast::ForStatement<'a>) {
        self.opaque = true;
    }
    fn visit_for_of_statement(&mut self, _: &oxc_ast::ast::ForOfStatement<'a>) {
        self.opaque = true;
    }
    fn visit_for_in_statement(&mut self, _: &oxc_ast::ast::ForInStatement<'a>) {
        self.opaque = true;
    }
    fn visit_while_statement(&mut self, _: &oxc_ast::ast::WhileStatement<'a>) {
        self.opaque = true;
    }
    fn visit_do_while_statement(&mut self, _: &oxc_ast::ast::DoWhileStatement<'a>) {
        self.opaque = true;
    }
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {
        self.opaque = true;
    }
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {
        self.opaque = true;
    }
    fn visit_class(&mut self, _: &Class<'a>) {
        self.opaque = true;
    }
    fn visit_continue_statement(&mut self, _: &oxc_ast::ast::ContinueStatement<'a>) {
        self.opaque = true;
    }
    fn visit_try_statement(&mut self, _: &oxc_ast::ast::TryStatement<'a>) {
        self.opaque = true;
    }
}
