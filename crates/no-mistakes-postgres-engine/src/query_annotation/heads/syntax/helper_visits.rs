//! Record source helper facts in the original AST visit.
use super::{span, Syntax};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Function, FunctionType, Statement};

impl Syntax {
    pub(super) fn parameter_call(&mut self, value: &CallExpression<'_>) {
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&value.callee) else {
            return;
        };
        let valid = !value.optional
            && value
                .arguments
                .iter()
                .all(|argument| argument.as_expression().is_some());
        let arguments = if valid {
            value
                .arguments
                .iter()
                .filter_map(|argument| argument.as_expression())
                .map(super::head)
                .collect()
        } else {
            Vec::new()
        };
        self.parameter_calls
            .push(super::super::parameter_heads::CallSite {
                callee: span(callee.span),
                call: span(value.span),
                arguments,
                valid,
            });
    }

    pub(super) fn collect_function_heads(&mut self, value: &Function<'_>) {
        if !self.collect_helper_heads || value.r#type != FunctionType::FunctionDeclaration {
            return;
        }
        let Some(id) = &value.id else {
            return;
        };
        let declaration = span(id.span);
        if value.params.rest.is_none() {
            let parameters = value
                .params
                .items
                .iter()
                .map(|parameter| {
                    (parameter.decorators.is_empty()
                        && parameter.initializer.is_none()
                        && !parameter.optional)
                        .then(|| match &parameter.pattern {
                            BindingPattern::BindingIdentifier(identifier) => {
                                Some(span(identifier.span))
                            }
                            _ => None,
                        })
                        .flatten()
                })
                .collect::<Option<Vec<_>>>();
            if let Some(parameters) = parameters {
                self.parameter_functions.insert(
                    declaration,
                    super::super::parameter_heads::Function {
                        parameters,
                        span: span(value.span),
                        entry_call: entry_call(value),
                    },
                );
            }
        }
        if let Some(candidate) = super::super::async_returns::function(value) {
            self.async_returns.insert(declaration, candidate);
        }
        if let Some(summary) =
            super::super::helper_records::function(&mut self.fields, declaration, value)
        {
            self.record_returns.insert(declaration, summary);
        }
        if let Some(candidate) = super::super::returned_params::function(value) {
            self.returned_params.insert(declaration, candidate);
        }
        let effects = super::super::effects::function(value);
        if effects.iter().any(Option::is_some) {
            self.effect_functions.insert(declaration, effects);
        }
        if let Some(summary) = super::super::helper_heads::function(value) {
            if let Some(reference) = summary.head.reference() {
                self.return_sinks.insert(reference);
            }
            self.helper_returns.insert(declaration, summary);
        }
        if let Some(candidate) = super::super::finite_returns::function(value) {
            if super::super::finite_returns::plain_params(value) {
                self.primitive_functions.insert(declaration);
            }
            self.return_sinks.extend(candidate.returned_locals());
            self.finite_returns.insert(declaration, candidate);
        }
    }
}

fn entry_call(value: &Function<'_>) -> Option<super::super::Span> {
    let first = value.body.as_ref()?.statements.first()?;
    let mut expression = match first {
        Statement::ExpressionStatement(statement) => &statement.expression,
        Statement::ReturnStatement(statement) => statement.argument.as_ref()?,
        _ => return None,
    };
    loop {
        expression = unwrap_ts_wrappers(expression);
        if let Expression::AwaitExpression(awaited) = expression {
            expression = &awaited.argument;
            continue;
        }
        return match expression {
            Expression::CallExpression(call) => Some(span(call.span)),
            _ => None,
        };
    }
}
