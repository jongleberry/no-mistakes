impl<'a> Visit<'a> for MemberReadVisitor<'_> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(init) = &decl.init {
            let modules = self.modules(init);
            self.bind(&decl.id, modules);
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.pass_on_assigned(assign);
        let modules = self.modules(&assign.right);
        if !modules.is_empty() {
            match &assign.left {
                AssignmentTarget::AssignmentTargetIdentifier(id) => {
                    self.bind_name(id.name.as_str(), modules);
                }
                AssignmentTarget::StaticMemberExpression(member) => {
                    if let Some(local) = holder(&member.object) {
                        let key = member.property.name.as_str();
                        let held = modules.into_iter().map(|module| module.held_by(key));
                        self.bind_name(local, held.collect());
                    }
                }
                AssignmentTarget::ObjectAssignmentTarget(object) => {
                    for property in &object.properties {
                        let name = match property {
                            AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(id) => {
                                Some(id.binding.name.to_string())
                            }
                            AssignmentTargetProperty::AssignmentTargetPropertyProperty(prop) => {
                                property_key_name(&prop.name)
                            }
                        };
                        self.record(&members(&modules, name.as_deref()));
                    }
                }
                _ => {}
            }
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        let object = self.modules(&member.object);
        self.record(&members(&object, Some(member.property.name.as_str())));
        walk::walk_static_member_expression(self, member);
    }

    fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
        let object = self.modules(&member.object);
        self.record(&members(&object, static_string_expr(&member.expression).as_deref()));
        walk::walk_computed_member_expression(self, member);
    }

    fn visit_jsx_member_expression(&mut self, member: &JSXMemberExpression<'a>) {
        let object = self.jsx_modules(&member.object);
        self.record(&members(&object, Some(member.property.name.as_str())));
        walk::walk_jsx_member_expression(self, member);
    }

    fn visit_if_statement(&mut self, branch: &IfStatement<'a>) {
        let Some(alternate) = &branch.alternate else {
            return walk::walk_if_statement(self, branch);
        };
        self.visit_expression(&branch.test);
        let mut before = std::mem::take(&mut self.passed_on);
        self.visit_statement(&branch.consequent);
        let first = std::mem::take(&mut self.passed_on);
        self.visit_statement(alternate);
        let second = std::mem::take(&mut self.passed_on);
        before.extend(chosen(first.into_iter().collect(), second.into_iter().collect()));
        self.passed_on = before;
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        if let Some(value) = export.declaration.as_expression() {
            self.pass_on(Some("default"), value);
        }
        walk::walk_export_default_declaration(self, export);
    }

    fn visit_ts_export_assignment(&mut self, export: &TSExportAssignment<'a>) {
        self.pass_on(None, &export.expression);
        walk::walk_ts_export_assignment(self, export);
    }

    /// `import("./x").then(({ name }) => …)`.
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.pass_on_arguments(call);
        if is_object_assign(call) {
            let target = call.arguments.first().and_then(Argument::as_expression);
            if let Some(local) = target.and_then(holder) {
                self.bind_name(local, self.argument_modules(&call.arguments[1..]));
            }
        }
        if let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() {
            let params = match call.arguments.first() {
                Some(Argument::ArrowFunctionExpression(function)) => Some(&function.params),
                Some(Argument::FunctionExpression(function)) => Some(&function.params),
                _ => None,
            };
            if let Some(param) = params.and_then(|params| params.items.first()) {
                if member.property.name == "then" {
                    self.bind(&param.pattern, imported_module(&member.object));
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}
