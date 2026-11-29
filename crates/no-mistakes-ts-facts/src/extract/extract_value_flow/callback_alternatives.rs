use super::*;

impl ImportCollector {
    pub(super) fn note_callback_binding(
        &mut self,
        declarator: &VariableDeclarator<'_>,
        init: &Expression<'_>,
    ) {
        if self
            .unreachable_value_binding_after
            .is_some_and(|cutoff| declarator.span.start >= cutoff)
        {
            return;
        }
        let BindingPattern::BindingIdentifier(binding) = &declarator.id else {
            return;
        };
        if let (Some(scope), Some(value)) = (
            self.callee_binding_scope(binding.name.as_str()),
            self.callback_alternative(init),
        ) {
            self.value_flow
                .callback_bindings
                .entry(scope)
                .or_default()
                .insert(binding.name.to_string(), value);
        }
    }

    pub(in super::super) fn note_callback_arguments(&mut self, call: &CallExpression<'_>) {
        for (slot, argument) in call.arguments.iter().enumerate() {
            if let Some(value) = argument
                .as_expression()
                .and_then(|expression| self.callback_alternative(expression))
            {
                self.value_flow
                    .callback_arguments
                    .insert((call.span.start, call.span.end, slot), value);
            }
        }
    }

    fn callback_alternative(&self, expression: &Expression<'_>) -> Option<ValueExpression> {
        let value = match expressions::unwrap_value_wrappers(expression) {
            Expression::ConditionalExpression(value) => ValueExpression::Either(
                self.callback_arm(&value.consequent),
                self.callback_arm(&value.alternate),
            ),
            Expression::LogicalExpression(value)
                if value.operator == oxc_syntax::operator::LogicalOperator::Coalesce =>
            {
                ValueExpression::Nullish(
                    self.callback_arm(&value.left),
                    self.callback_arm(&value.right),
                )
            }
            Expression::SequenceExpression(sequence) => {
                return self.callback_alternative(sequence.expressions.last()?);
            }
            _ => return None,
        };
        Some(value)
    }

    fn callback_arm(&self, expression: &Expression<'_>) -> std::sync::Arc<ValueExpression> {
        std::sync::Arc::new(
            self.callback_alternative(expression)
                .unwrap_or_else(|| self.value_expression(expression)),
        )
    }
}
