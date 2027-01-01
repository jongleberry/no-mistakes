/// Finds registrations on `register_object`, and tracks where another binding
/// takes that name and which const strings are in scope.
struct BackendRouteVisitor<'s> {
    source: &'s str,
    register_object: &'s str,
    in_scope: bool,
    express_receivers: std::collections::HashSet<u32>,
    /// `globalThis.Bun` still names Bun only while `globalThis` is not rebound.
    global_this_visible: bool,
    const_strings: Rc<HashMap<String, String>>,
    results: Vec<(String, u32)>,
}

impl BackendRouteVisitor<'_> {
    /// Hide what the bindings of a scope shadow. `binds` answers for one name.
    fn shadow(&mut self, binds: impl Fn(&str) -> bool) {
        self.in_scope &= !binds(self.register_object);
        if self.register_object == "Bun" {
            self.global_this_visible &= !binds("globalThis");
        }
    }

    /// Run `walk` in a scope. The strings are shared until written, so an
    /// unchanged scope copies nothing.
    fn scoped(&mut self, binds: impl Fn(&str) -> bool, walk: impl FnOnce(&mut Self)) {
        let in_scope = self.in_scope;
        let global_this_visible = self.global_this_visible;
        let const_strings = self.const_strings.clone();
        self.shadow(binds);
        walk(self);
        self.in_scope = in_scope;
        self.global_this_visible = global_this_visible;
        self.const_strings = const_strings;
    }

    fn forget(&mut self, id: Option<&BindingIdentifier>) {
        if let Some(id) = id {
            set_const_string(&mut self.const_strings, id.name.as_str(), None);
        }
    }
}

impl<'a> Visit<'a> for BackendRouteVisitor<'_> {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        match statement {
            Statement::FunctionDeclaration(func) => self.forget(func.id.as_ref()),
            Statement::ClassDeclaration(class) => self.forget(class.id.as_ref()),
            _ => {}
        }
        walk::walk_statement(self, statement);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        record_var_decl_const_strings(declaration, &mut self.const_strings);
        self.scoped(
            |name| variable_declaration_shadows_name(declaration, name),
            |this| walk::walk_variable_declaration(this, declaration),
        );
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.in_scope || self.express_receivers.contains(&call.span.start) {
            record_registration(
                call,
                self.register_object,
                self.global_this_visible,
                self.in_scope,
                self.source,
                &self.const_strings,
                &mut self.results,
            );
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.scoped(
            |name| {
                function_name_shadows_name(function, name)
                    || params_shadow_name(&function.params, name)
            },
            |this| {
                this.forget(function.id.as_ref());
                clear_params_const_strings(&function.params, &mut this.const_strings);
                walk::walk_function(this, function, flags);
            },
        );
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.scoped(
            |name| params_shadow_name(&arrow.params, name),
            |this| {
                clear_params_const_strings(&arrow.params, &mut this.const_strings);
                walk::walk_arrow_function_expression(this, arrow);
            },
        );
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        // The enclosing function scope restores this.
        self.shadow(|name| statements_shadow_name(&body.statements, name));
        walk::walk_function_body(self, body);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.scoped(
            |name| statements_shadow_name(&block.body, name),
            |this| walk::walk_block_statement(this, block),
        );
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.scoped(
            |name| statements_shadow_name(&block.body, name),
            |this| walk::walk_static_block(this, block),
        );
    }

    fn visit_ts_module_block(&mut self, block: &TSModuleBlock<'a>) {
        self.scoped(
            |name| statements_shadow_name(&block.body, name),
            |this| walk::walk_ts_module_block(this, block),
        );
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        self.scoped(
            |name| class.id.as_ref().is_some_and(|id| id.name.as_str() == name),
            |this| {
                this.forget(class.id.as_ref());
                walk::walk_class(this, class);
            },
        );
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.scoped(
            |name| {
                clause
                    .param
                    .as_ref()
                    .is_some_and(|param| binding_pattern_contains_name(&param.pattern, name))
            },
            |this| {
                if let Some(param) = &clause.param {
                    clear_binding_pattern_names(&param.pattern, &mut this.const_strings);
                }
                walk::walk_catch_clause(this, clause);
            },
        );
    }

    fn visit_switch_statement(&mut self, switch: &SwitchStatement<'a>) {
        self.visit_expression(&switch.discriminant);
        self.scoped(
            |name| {
                switch
                    .cases
                    .iter()
                    .any(|case| statements_shadow_name(&case.consequent, name))
            },
            |this| this.visit_switch_cases(&switch.cases),
        );
    }

    fn visit_for_statement(&mut self, statement: &ForStatement<'a>) {
        self.scoped(
            |name| {
                matches!(&statement.init,
                    Some(ForStatementInit::VariableDeclaration(declaration))
                        if variable_declaration_shadows_name(declaration, name))
            },
            |this| walk::walk_for_statement(this, statement),
        );
    }

    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.scoped(
            |name| loop_head_declares(&statement.left, name),
            |this| walk::walk_for_in_statement(this, statement),
        );
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.scoped(
            |name| loop_head_declares(&statement.left, name),
            |this| walk::walk_for_of_statement(this, statement),
        );
    }
}

fn loop_head_declares(left: &ForStatementLeft, name: &str) -> bool {
    matches!(left, ForStatementLeft::VariableDeclaration(declaration)
        if variable_declaration_shadows_name(declaration, name))
}
