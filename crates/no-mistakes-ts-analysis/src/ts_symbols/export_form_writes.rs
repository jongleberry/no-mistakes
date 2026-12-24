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

impl<'a> Visit<'a> for BindingWrites {
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.rewritten.insert(id.name.to_string());
        }
        walk::walk_simple_assignment_target(self, target);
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
