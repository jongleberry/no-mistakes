use super::*;
use oxc_span::GetSpan;

impl<'a> Visit<'a> for Constants<'_, '_> {
    fn visit_variable_declaration(&mut self, value: &VariableDeclaration<'a>) {
        if value.kind.is_const() {
            for declaration in &value.declarations {
                if let BindingPattern::BindingIdentifier(binding) = &declaration.id {
                    if !self.wanted.contains(&span(binding.span)) {
                        continue;
                    }
                    let Some(init) = declaration.init.as_ref() else {
                        continue;
                    };
                    let value = input(
                        init,
                        &mut self.syntax.env_references,
                        &self.syntax.template_binds,
                    );
                    let binding = span(binding.span);
                    if self.syntax.ratchet_members.is_some() {
                        self.syntax
                            .ratchet_init_spans
                            .insert(binding, span(init.span()));
                    }
                    match &value {
                        Input::Sql {
                            parameterized: Some(_),
                            ..
                        } if !self.syntax.safe_parameterized.contains(&binding) => {
                            if self.syntax.ratchet_members.is_some() {
                                self.syntax
                                    .ratchet_constants
                                    .entry(binding)
                                    .or_default()
                                    .push(value);
                            }
                        }
                        Input::Sql { .. } => {
                            self.syntax.constants.insert(binding, value);
                        }
                        _ if self.syntax.ratchet_members.is_some()
                            && matches!(
                                unwrap_ts_wrappers(init),
                                Expression::ConditionalExpression(_)
                            ) =>
                        {
                            let mut alternatives = Vec::new();
                            super::super::embedded::query_text_alternatives(init, |branch| {
                                if input::non_query_object(branch) {
                                    return;
                                }
                                let literal =
                                    input::literal_member_input(branch, span(branch.span()));
                                alternatives.push(literal.unwrap_or_else(|| {
                                    input(
                                        branch,
                                        &mut self.syntax.env_references,
                                        &self.syntax.template_binds,
                                    )
                                }));
                            });
                            self.syntax.ratchet_constants.insert(binding, alternatives);
                        }
                        _ => {}
                    }
                }
            }
        }
        walk::walk_variable_declaration(self, value);
    }
}
