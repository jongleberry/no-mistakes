use super::*;

impl<'a> Visit<'a> for Constants<'_, '_> {
    fn visit_variable_declaration(&mut self, value: &VariableDeclaration<'a>) {
        if value.kind.is_const() {
            for declaration in &value.declarations {
                if let BindingPattern::BindingIdentifier(binding) = &declaration.id {
                    if !self.wanted.contains(&span(binding.span)) {
                        continue;
                    }
                    let value = declaration.init.as_ref().map_or(Input::Unknown, |value| {
                        input(
                            value,
                            &mut self.syntax.env_references,
                            &self.syntax.template_binds,
                        )
                    });
                    let binding = span(binding.span);
                    match &value {
                        Input::Sql {
                            parameterized: Some(_),
                            ..
                        } if !self.syntax.safe_parameterized.contains(&binding) => {
                            if self.syntax.ratchet_members.is_some() {
                                self.syntax.ratchet_tagged_constants.insert(binding, value);
                            }
                        }
                        Input::Sql { .. } => {
                            self.syntax.constants.insert(binding, value);
                        }
                        _ => {}
                    }
                }
            }
        }
        walk::walk_variable_declaration(self, value);
    }
}
