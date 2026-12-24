/// A default (`{ parse = fallback }`) or a rest object is a new value.
fn binds_required_value(pattern: &BindingPattern<'_>, local: &str) -> bool {
    let is_local = |pattern: &BindingPattern<'_>| {
        matches!(pattern, BindingPattern::BindingIdentifier(id) if id.name == local)
    };
    match pattern {
        BindingPattern::ObjectPattern(object) => {
            object.properties.iter().any(|property| is_local(&property.value))
        }
        _ => is_local(pattern),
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
