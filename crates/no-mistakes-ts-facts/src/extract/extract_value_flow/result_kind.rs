use super::*;

impl ImportCollector {
    pub(in super::super) fn record_function_result_kind(
        &mut self,
        function: &oxc_ast::ast::Function<'_>,
    ) {
        let simple_parameters = function.generator
            && function.params.rest.is_none()
            && function.params.items.iter().all(|param| {
                param.initializer.is_none()
                    && matches!(
                        &param.pattern,
                        oxc_ast::ast::BindingPattern::BindingIdentifier(_)
                    )
            });
        self.record_callable_result_kind(function.r#async, function.generator, simple_parameters);
    }

    pub(in super::super) fn record_callable_result_kind(
        &mut self,
        is_async: bool,
        generator: bool,
        simple_parameters: bool,
    ) {
        if self.collect_value_flow {
            if let Some(owner) = self.current_function_id() {
                if is_async {
                    self.value_flow.async_callables.insert(owner);
                }
                if generator {
                    self.value_flow.generator_callables.insert(owner);
                    if simple_parameters {
                        self.value_flow
                            .callbacks
                            .generators_with_simple_parameters
                            .insert(owner);
                    }
                }
            }
        }
    }

    pub(in super::super) fn note_discarded_callback_call(&mut self, expression: &Expression<'_>) {
        if !self.collect_value_flow {
            return;
        }
        let expression = match super::expressions::unwrap_value_wrappers(expression) {
            Expression::UnaryExpression(unary)
                if unary.operator == oxc_syntax::operator::UnaryOperator::Void =>
            {
                super::expressions::unwrap_value_wrappers(&unary.argument)
            }
            expression => expression,
        };
        if let Expression::CallExpression(call) = expression {
            self.value_flow
                .callbacks
                .discarded_calls
                .insert((call.span.start, call.span.end));
        }
    }

    pub(in super::super) fn record_await_end(&mut self, end: u32) {
        if self.collect_value_flow {
            if let Some(owner) = self.current_function_id() {
                let first = self
                    .value_flow
                    .scoped_handles
                    .first_await_ends
                    .entry(owner)
                    .or_insert(end);
                *first = (*first).min(end);
            }
        }
    }
}
