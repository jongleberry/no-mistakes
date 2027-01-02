impl<'a> Visit<'a> for RouteRefVisitor<'a, '_> {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        register_router_bindings_from_statement(statement, &mut self.router);
        let nested = std::mem::replace(&mut self.nested, true);
        let no_helpers = HashSet::new();
        let own_declarations = if nested {
            &no_helpers
        } else {
            self.local_helpers
        };
        register_helper_bindings_from_statement(statement, &mut self.helpers, own_declarations);
        walk::walk_statement(self, statement);
        self.nested = nested;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !self.record_playwright_request(call) {
            check_call_for_route_ref(
                call,
                self.source,
                self.file,
                &self.router,
                self.fetch_env,
                &mut self.route_refs,
            );
        }
        if !self.summarized {
            collect_route_context_helper_ref(
                call,
                self.source,
                self.file,
                &self.router,
                self.fetch_env,
                &self.helpers,
                self.local_helpers,
                &mut self.helper_refs,
            );
        }
        mark_playwright_fixture_callbacks(call, &self.router, &mut self.playwright_fixture_callbacks);
        walk::walk_call_expression(self, call);
    }

    fn visit_jsx_attribute(&mut self, attribute: &JSXAttribute<'a>) {
        let is_link = matches!(&attribute.name, JSXAttributeName::Identifier(id)
            if id.name == "href" || id.name == "to");
        if !is_link {
            walk::walk_jsx_attribute(self, attribute);
            return;
        }
        if let Some(pattern) = link_attribute_pattern(attribute) {
            self.route_refs.push(RouteRef {
                pattern,
                file: self.file.to_string(),
                line: byte_offset_to_line(self.source, attribute.span.start as usize),
                method: Some("GET".to_string()),
                kind: RouteRefKind::Navigation,
            });
        }
        let value = match &attribute.value {
            Some(JSXAttributeValue::ExpressionContainer(container)) => {
                container.expression.as_expression()
            }
            _ => None,
        };
        let Some(value) = value else {
            walk::walk_jsx_attribute(self, attribute);
            return;
        };
        self.record_value(value, attribute.span.start, Some("GET".to_string()), RouteRefKind::Navigation);
        self.walk_recorded_value(|this| walk::walk_jsx_attribute(this, attribute));
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if self.summarized || !property_key_is_route_href(&property.key) {
            walk::walk_object_property(self, property);
            return;
        }
        self.record_value(&property.value, property.span.start, None, RouteRefKind::Navigation);
        self.walk_recorded_value(|this| walk::walk_object_property(this, property));
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        register_helper_assignment_alias(assignment, &mut self.helpers);
        register_playwright_assignment_binding(assignment, &mut self.router);
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.walk_function_scope(|this| {
            remove_shadowed_function_binding(function, &mut this.router);
            remove_shadowed_helper_function_binding(function, &mut this.helpers);
            this.bind_fn_params(&function.params, function.span.start);
            walk::walk_function(this, function, flags);
        });
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.walk_function_scope(|this| {
            this.bind_fn_params(&arrow.params, arrow.span.start);
            walk::walk_arrow_function_expression(this, arrow);
        });
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        self.hoist(&body.statements);
        walk::walk_function_body(self, body);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.scoped(|this| {
            this.hoist(&block.body);
            walk::walk_block_statement(this, block);
        });
        collect_var_helper_bindings_for_scope(&block.body, &mut self.helpers);
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.scoped(|this| {
            this.hoist(&block.body);
            walk::walk_static_block(this, block);
        });
    }

    fn visit_ts_module_block(&mut self, block: &TSModuleBlock<'a>) {
        self.scoped(|this| {
            this.hoist(&block.body);
            walk::walk_ts_module_block(this, block);
        });
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        self.scoped(|this| {
            remove_shadowed_class_binding(class, &mut this.router);
            remove_shadowed_helper_class_binding(class, &mut this.helpers);
            walk::walk_class(this, class);
        });
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.scoped(|this| {
            if let Some(param) = &clause.param {
                remove_shadowed_binding(&param.pattern, &mut this.router);
                remove_shadowed_helper_binding(&param.pattern, &mut this.helpers);
            }
            walk::walk_catch_clause(this, clause);
        });
    }

    fn visit_switch_statement(&mut self, switch: &SwitchStatement<'a>) {
        self.visit_expression(&switch.discriminant);
        self.scoped(|this| {
            for case in &switch.cases {
                collect_scope_router_bindings(&case.consequent, &mut this.router);
                collect_scope_helper_bindings(&case.consequent, &mut this.helpers);
            }
            this.visit_switch_cases(&switch.cases);
        });
    }

    fn visit_for_statement(&mut self, statement: &ForStatement<'a>) {
        self.scoped(|this| {
            match &statement.init {
                Some(ForStatementInit::VariableDeclaration(declaration)) => {
                    this.visit_variable_declaration(declaration);
                    collect_router_bindings_from_var_decl(declaration, &mut this.router);
                    remove_shadowed_helper_var_bindings(
                        declaration,
                        &mut this.helpers,
                        &HashSet::new(),
                    );
                }
                Some(init) => this.visit_for_statement_init(init),
                None => {}
            }
            if let Some(test) = &statement.test {
                this.visit_expression(test);
            }
            if let Some(update) = &statement.update {
                this.visit_expression(update);
            }
            this.visit_statement(&statement.body);
        });
    }

    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.visit_loop_head(&statement.left, &statement.right);
        self.visit_loop_body(Some(&statement.left), &statement.body);
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.visit_loop_head(&statement.left, &statement.right);
        self.visit_loop_body(Some(&statement.left), &statement.body);
    }

    fn visit_while_statement(&mut self, statement: &WhileStatement<'a>) {
        self.visit_expression(&statement.test);
        self.visit_loop_body(None, &statement.body);
    }
}
