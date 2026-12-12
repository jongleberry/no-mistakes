#[derive(Default)]
struct CursorGuards {
    bindings: FxHashSet<String>,
    shadowed_bindings: FxHashSet<String>,
    writes: FxHashMap<String, Vec<u32>>,
    opaque: bool,
    chunk_arguments: bool,
    chunk_mapper: bool,
    chunk_tags: FxHashSet<String>,
    escaped: FxHashSet<String>,
}

impl CursorGuards {
    fn visit_mapper(
        &mut self,
        callee: &Expression<'_>,
        params: &oxc_ast::ast::FormalParameters<'_>,
        visit_body: impl FnOnce(&mut Self),
    ) {
        self.visit_expression(callee);
        // Only captures can expose an outer array. Preserve escapes before this call.
        let outer = std::mem::take(&mut self.escaped);
        visit_body(self);
        restore_outer_escapes(&mut self.escaped, params, outer);
    }

    fn record_escape(&mut self, expression: &Expression<'_>) {
        // A chunk source read through ids[i] exposes the element alone.
        let names = if self.chunk_arguments {
            exposed_bindings(expression, true)
        } else {
            cursor_plain_references(expression, false)
        };
        self.escaped.extend(names);
    }
}

impl<'a> Visit<'a> for CursorGuards {
    fn visit_variable_declarator(&mut self, declaration: &oxc_ast::ast::VariableDeclarator<'a>) {
        if let (true, Some(Expression::Identifier(id))) = (
            self.chunk_arguments,
            declaration
                .init
                .as_ref()
                .map(Expression::get_inner_expression),
        ) {
            self.escaped.insert(id.name.to_string());
        }
        walk::walk_variable_declarator(self, declaration);
    }

    fn visit_binding_identifier(&mut self, identifier: &oxc_ast::ast::BindingIdentifier<'a>) {
        if self.chunk_mapper {
            return;
        }
        if !self.bindings.insert(identifier.name.to_string()) && self.chunk_arguments {
            self.shadowed_bindings.insert(identifier.name.to_string());
        }
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        for (name, _, _) in extract_value_flow::write_targets::targets(&assignment.left) {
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
        if let (true, Expression::StaticMemberExpression(member)) =
            (self.chunk_arguments, &call.callee)
        {
            // The receiver of a chained call can be a fresh slice or a single element.
            if !matches!(
                member.property.name.as_str(),
                "slice" | "includes" | "join" | "indexOf" | "lastIndexOf" | "at"
            ) {
                self.record_escape(&member.object);
            }
        } else {
            self.escaped
                .extend(cursor_plain_references(&call.callee, true));
        }
        for argument in &call.arguments {
            if let Some(expression) = argument.as_expression() {
                self.record_escape(expression);
            } else if let (true, Argument::SpreadElement(spread)) = (self.chunk_arguments, argument)
            {
                // A direct spread exposes elements, while ...[ids] passes ids itself.
                if !direct_spread(spread) {
                    self.record_escape(&spread.argument);
                }
            } else {
                self.opaque = true;
            }
        }
        let chunk_map = self.chunk_arguments
            && matches!(&call.callee, Expression::StaticMemberExpression(member) if member.property.name == "map");
        let previous_mapper = self.chunk_mapper;
        self.chunk_mapper |= chunk_map;
        match (chunk_map, call.arguments.as_slice()) {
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
        if let (true, Expression::Identifier(tag)) = (self.chunk_arguments, &tagged.tag) {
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

fn restore_outer_escapes(
    escapes: &mut FxHashSet<String>,
    params: &oxc_ast::ast::FormalParameters<'_>,
    outer: FxHashSet<String>,
) {
    for binding in params
        .items
        .iter()
        .flat_map(|param| param.pattern.get_binding_identifiers())
    {
        escapes.remove(binding.name.as_str());
    }
    escapes.extend(outer);
}
