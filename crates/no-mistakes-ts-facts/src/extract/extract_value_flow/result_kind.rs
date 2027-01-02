#[path = "arithmetic.rs"]
mod arithmetic;
use super::{Expression, ImportCollector};

impl ImportCollector {
    pub(in super::super) fn record_function_result_kind(
        &mut self,
        function: &oxc_ast::ast::Function<'_>,
    ) {
        if self.collect_value_flow && arithmetic::factory(function) {
            if let Some(owner) = self.current_function_id() {
                self.value_flow.callbacks.arithmetic_factories.insert(owner);
            }
        }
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
        match super::expressions::unwrap_value_wrappers(expression) {
            Expression::CallExpression(call) => {
                self.value_flow
                    .callbacks
                    .discarded_calls
                    .insert((call.span.start, call.span.end));
            }
            Expression::UnaryExpression(unary)
                if unary.operator == oxc_syntax::operator::UnaryOperator::Void =>
            {
                self.note_discarded_callback_call(&unary.argument);
            }
            Expression::SequenceExpression(sequence) => {
                for operand in &sequence.expressions {
                    self.note_discarded_callback_call(operand);
                }
            }
            Expression::ConditionalExpression(conditional) => {
                self.note_discarded_callback_call(&conditional.consequent);
                self.note_discarded_callback_call(&conditional.alternate);
            }
            _ => {}
        }
    }

    pub(in super::super) fn note_discarded_expression_calls(
        &mut self,
        expression: &Expression<'_>,
    ) {
        if !self.collect_value_flow {
            return;
        }
        match expression {
            Expression::UnaryExpression(unary)
                if unary.operator == oxc_syntax::operator::UnaryOperator::Void =>
            {
                self.note_discarded_callback_call(&unary.argument);
            }
            Expression::SequenceExpression(sequence) => {
                for operand in sequence
                    .expressions
                    .iter()
                    .take(sequence.expressions.len().saturating_sub(1))
                {
                    self.note_discarded_callback_call(operand);
                }
            }
            _ => {}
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

impl ImportCollector {
    pub(in super::super) fn note_array_spread_calls(
        &mut self,
        array: &oxc_ast::ast::ArrayExpression<'_>,
    ) {
        if self.collect_per_item_calls && self.collect_value_flow {
            for element in &array.elements {
                if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = element {
                    if let Expression::CallExpression(call) =
                        crate::syntax_helpers::unwrap_ts_wrappers(&spread.argument)
                    {
                        self.value_flow
                            .callbacks
                            .array_spread_calls
                            .insert(call.span.start);
                    }
                }
            }
        }
    }
}
