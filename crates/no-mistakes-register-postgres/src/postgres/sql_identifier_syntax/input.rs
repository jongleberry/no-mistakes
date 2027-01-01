use super::{
    chain, span, template_binds, unwrap_ts_wrappers, BindingPattern, CallExpression, Expression,
    FxHashMap, Input, Span, Syntax, VariableDeclaration,
};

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
            if non_query_object(init) {
                self.non_query_objects.insert(span(binding.span));
                continue;
            }
            if let Some(text) = literal_sql(init) {
                self.member_literals.insert(span(binding.span), text);
            }
            let mut aliases = Vec::new();
            super::super::embedded::query_text_alternatives(init, |branch| {
                if let Expression::Identifier(reference) = unwrap_ts_wrappers(branch) {
                    aliases.push(span(reference.span));
                } else if non_query_object(branch) {
                    // Apply the same escape check to conditional options as to direct ones.
                    self.non_query_objects.insert(span(binding.span));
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
            if non_string_literal(argument) {
                self.literal_member_spans.push(span(call.span));
                return;
            }
            if non_query_object(argument) {
                return;
            }
            let value = if let Expression::CallExpression(builder) = unwrap_ts_wrappers(argument) {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&builder.callee) {
                    self.member_builders.insert(span(id.span));
                    Input::Reference(span(id.span))
                } else {
                    Input::Unknown
                }
            } else if super::super::embedded::uncertain_text(call) {
                Input::Unknown
            } else if let Some(text) = literal_sql(argument) {
                Input::Sql {
                    text,
                    source_span: span(call.span),
                    holes: vec![],
                    parameterized: None,
                    positions: vec![],
                }
            } else {
                input(argument, &mut self.env_references, &self.template_binds)
            };
            outputs.push((span(call.span), value));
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
            text: no_mistakes_core::ast::js_literal(value).into_owned(),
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
                part.value.cooked.as_ref().is_some_and(|_| {
                    no_mistakes_core::ast::template_quasi_text(part).contains(&prefix)
                })
            }) {
                prefix.push('_');
            }
            for (index, quasi) in value.quasis.iter().enumerate() {
                let Some(_) = &quasi.value.cooked else {
                    return Input::Unknown;
                };
                let cooked = no_mistakes_core::ast::template_quasi_text(quasi);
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

pub(crate) fn literal_sql(expr: &Expression<'_>) -> Option<String> {
    let mut stack = vec![expr];
    let mut text = String::new();
    while let Some(part) = stack.pop() {
        match unwrap_ts_wrappers(part) {
            Expression::BinaryExpression(binary)
                if binary.operator == oxc_syntax::operator::BinaryOperator::Addition =>
            {
                stack.push(&binary.right);
                stack.push(&binary.left);
            }
            Expression::StringLiteral(s) => text.push_str(&no_mistakes_core::ast::js_literal(s)),
            Expression::TemplateLiteral(t)
                if t.expressions.is_empty() && t.quasis[0].value.cooked.is_some() =>
            {
                text.push_str(&no_mistakes_core::ast::template_quasi_text(&t.quasis[0]));
            }
            _ => return None,
        }
    }
    Some(text)
}

pub(crate) fn non_string_literal(expression: &Expression<'_>) -> bool {
    let value = unwrap_ts_wrappers(expression);
    value.is_literal() && !value.is_string_literal()
}

// A spread, dynamic key or explicit prototype can still supply query text.
pub(super) fn non_query_object(expression: &Expression<'_>) -> bool {
    use oxc_ast::ast::ObjectPropertyKind;
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expression) else {
        return false;
    };
    object.properties.iter().all(|property| {
        let key = match property {
            ObjectPropertyKind::ObjectProperty(value) => &value.key,
            ObjectPropertyKind::MethodProperty(method) => &method.key,
            ObjectPropertyKind::SpreadProperty(_) => return false,
        };
        key.static_name()
            .is_some_and(|name| name != "text" && name != "__proto__")
    })
}
