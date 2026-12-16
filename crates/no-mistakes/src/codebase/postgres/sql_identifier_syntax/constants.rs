use super::{
    input, span, unwrap_ts_wrappers, walk, BindingPattern, Constants, Expression, Input,
    VariableDeclaration, Visit,
};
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
                            && (input::non_string_literal(init)
                                || matches!(
                                    unwrap_ts_wrappers(init),
                                    Expression::ConditionalExpression(_)
                                )) =>
                        {
                            // An empty list distinguishes proven non-query values from opaque initializers.
                            let safe_options = self.syntax.non_query_objects.remove(&binding);
                            let mut alternatives = Vec::new();
                            super::super::embedded::query_text_alternatives(init, |branch| {
                                if input::non_string_literal(branch) {
                                    self.syntax.literal_bindings.insert(binding);
                                    return;
                                }
                                if safe_options && input::non_query_object(branch) {
                                    return;
                                }
                                let item = input(
                                    branch,
                                    &mut self.syntax.env_references,
                                    &self.syntax.template_binds,
                                );
                                // Static concatenations are already in the initializer digest.
                                // Adding a SQL prefix would invalidate existing allowances.
                                if matches!(item, Input::Unknown) {
                                    if let Some(text) = input::literal_sql(branch) {
                                        if super::super::embedded::baseline_statement(&text) {
                                            self.syntax.initializer_sql.insert(binding);
                                        }
                                        return;
                                    }
                                }
                                alternatives.push(item);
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
