/// The names that the statements of a module declare.
#[derive(Default)]
struct TopLevelLocals {
    declared: HashSet<String>,
    /// Names that can hold an unchanged `require()` value, and whether an
    /// assignment can change them later.
    required: HashMap<String, bool>,
}

impl TopLevelLocals {
    fn of(program: &Program<'_>) -> Self {
        let mut locals = Self::default();
        for stmt in &program.body {
            let declaration = match stmt {
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                _ => stmt.as_declaration(),
            };
            match declaration {
                Some(Declaration::VariableDeclaration(var)) => {
                    let is_exported = matches!(stmt, Statement::ExportDeclaration(_));
                    locals.declare_variables(var, is_exported);
                }
                Some(declaration) => {
                    let name = declaration.id().map(|id| id.name.to_string());
                    if let Declaration::TSImportEqualsDeclaration(decl) = declaration {
                        locals.required.insert(decl.id.name.to_string(), false);
                    }
                    locals.declared.extend(name);
                }
                None => {}
            }
        }
        locals
    }

    fn declare_variables(&mut self, var: &VariableDeclaration<'_>, is_exported: bool) {
        let can_change =
            matches!(var.kind, VariableDeclarationKind::Var | VariableDeclarationKind::Let);
        for decl in &var.declarations {
            let names = decl.id.get_binding_identifiers();
            self.declared.extend(names.iter().map(|id| id.name.to_string()));
            if !is_exported {
                let required = required_names(&decl.id).into_iter();
                self.required.extend(required.map(|name| (name, can_change)));
            }
        }
    }
}

/// The names that hold a required value as it is. A default
/// (`{ parse = fallback }`) or a rest object is a new value.
fn required_names(pattern: &BindingPattern<'_>) -> Vec<String> {
    let name = |pattern: &BindingPattern<'_>| match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
        _ => None,
    };
    match pattern {
        BindingPattern::ObjectPattern(object) => {
            object.properties.iter().filter_map(|property| name(&property.value)).collect()
        }
        _ => name(pattern).into_iter().collect(),
    }
}

impl BindingWrites {
    fn replaces_member(&self, local: &str, name: &str) -> bool {
        self.members
            .get(local)
            .is_some_and(|members| members.contains(name) || members.contains(ANY_NAME))
    }

    /// Records a write to `name` of `object`, or to any member without a name.
    fn replace_member(&mut self, object: &Expression<'_>, name: Option<String>) {
        if let Expression::Identifier(id) = object.get_inner_expression() {
            let name = name.unwrap_or_else(|| ANY_NAME.to_string());
            self.members.entry(id.name.to_string()).or_default().insert(name);
        }
    }
}

impl<'a> Visit<'a> for BindingWrites {
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.rewritten.insert(id.name.to_string());
            }
            SimpleAssignmentTarget::StaticMemberExpression(member) => {
                self.replace_member(&member.object, Some(member.property.name.to_string()));
            }
            SimpleAssignmentTarget::ComputedMemberExpression(member) => {
                self.replace_member(&member.object, static_string_expr(&member.expression));
            }
            _ => {}
        }
        walk::walk_simple_assignment_target(self, target);
    }

    /// `Object.assign(lib, { parse })`. Another value than a plain object can
    /// replace any member.
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let values: Vec<_> = call.arguments.iter().filter_map(Argument::as_expression).collect();
        if let (true, [target, values @ ..]) = (is_object_assign(call), values.as_slice()) {
            for value in values {
                let Expression::ObjectExpression(object) = value.get_inner_expression() else {
                    self.replace_member(target, None);
                    continue;
                };
                for property in &object.properties {
                    let name = match property {
                        ObjectPropertyKind::ObjectProperty(property) => property_key_name(&property.key),
                        ObjectPropertyKind::MethodProperty(method) => property_key_name(&method.key),
                        ObjectPropertyKind::SpreadProperty(_) => None,
                    };
                    self.replace_member(target, name);
                }
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &oxc_ast::ast::AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.rewritten.insert(property.binding.name.to_string());
        walk::walk_assignment_target_property_identifier(self, property);
    }

    fn visit_variable_declaration(&mut self, var: &VariableDeclaration<'a>) {
        if var.kind == VariableDeclarationKind::Var {
            for id in var.declarations.iter().flat_map(|decl| decl.id.get_binding_identifiers()) {
                if !self.declared.insert(id.name.to_string()) {
                    self.rewritten.insert(id.name.to_string());
                }
            }
        }
        walk::walk_variable_declaration(self, var);
    }
}
