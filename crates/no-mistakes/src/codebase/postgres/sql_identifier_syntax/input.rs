use super::*;

impl Syntax<'_> {
    pub(super) fn record_member_constant_aliases(&mut self, declaration: &VariableDeclaration<'_>) {
        if self.ratchet_members.is_none() || !declaration.kind.is_const() {
            return;
        }
        for declarator in &declaration.declarations {
            let (BindingPattern::BindingIdentifier(binding), Some(init)) =
                (&declarator.id, declarator.init.as_ref())
            else {
                continue;
            };
            let mut aliases = Vec::new();
            super::super::embedded::query_text_alternatives(init, |branch| {
                if let Expression::Identifier(reference) = unwrap_ts_wrappers(branch) {
                    aliases.push(span(reference.span));
                }
            });
            if !aliases.is_empty() {
                self.ratchet_constant_aliases
                    .insert(span(binding.span), aliases);
            }
        }
    }

    pub(super) fn record_member_query(&mut self, call: &CallExpression<'_>) {
        let Some(outputs) = &mut self.ratchet_members else {
            return;
        };
        if super::super::embedded::member_query_receiver(call).is_none() {
            return;
        }
        let record = |argument| {
            outputs.push((
                span(call.span),
                input(argument, &mut self.env_references, &self.template_binds),
            ));
        };
        let text = super::super::embedded::member_query_text(call)
            .or_else(|| call.arguments.first().and_then(|arg| arg.as_expression()));
        if let Some(text) = text {
            super::super::embedded::query_text_alternatives(text, record);
        }
    }
}

pub(super) fn input(
    expression: &Expression<'_>,
    env: &mut FxHashMap<String, Span>,
    tags: &template_binds::TemplateBinds,
) -> Input {
    match unwrap_ts_wrappers(expression) {
        Expression::TaggedTemplateExpression(value) => tags.input(value),
        Expression::StringLiteral(value) => Input::Sql {
            text: crate::ast::js_literal(value).into_owned(),
            source_span: span(value.span),
            holes: Vec::new(),
            parameterized: None,
            positions: Vec::new(),
        },
        Expression::TemplateLiteral(value) => {
            let mut text = String::new();
            let mut holes = Vec::new();
            let mut prefix = "no_mistakes_low_hole_".to_string();
            while value.quasis.iter().any(|part| {
                part.value
                    .cooked
                    .as_ref()
                    .is_some_and(|_| crate::ast::template_quasi_text(part).contains(&prefix))
            }) {
                prefix.push('_');
            }
            for (index, quasi) in value.quasis.iter().enumerate() {
                let Some(_) = &quasi.value.cooked else {
                    return Input::Unknown;
                };
                let cooked = crate::ast::template_quasi_text(quasi);
                text.push_str(&cooked);
                if let Some(expression) = value.expressions.get(index) {
                    // Placeholder identity preserves which SQL position owns each input.
                    let placeholder = format!("{prefix}{index}");
                    text.push_str(&placeholder);
                    let source = chain(expression).and_then(|(root, parts)| {
                        (parts.len() == 3 && parts[0] == "process" && parts[1] == "env").then(
                            || {
                                let key = format!("process.env.{}", parts[2]);
                                env.insert(format!("{key}@{}", root.0), root);
                                format!("{key}@{}", root.0)
                            },
                        )
                    });
                    holes.push((placeholder, source));
                }
            }
            Input::Sql {
                text,
                holes,
                source_span: span(value.span),
                parameterized: None,
                positions: Vec::new(),
            }
        }
        Expression::Identifier(id) => Input::Reference(span(id.span)),
        _ => Input::Unknown,
    }
}

// Indirect receiver operations retain uncertainty without selecting data methods.
pub(super) fn indirect_executor_call(parts: &[String]) -> bool {
    parts.last().is_some_and(|name| {
        (parts.len() > 2 && name == "query")
            || (parts.len() >= 2 && matches!(name.as_str(), "call" | "apply" | "bind"))
    })
}
