use super::*;

#[path = "callback_aggregates.rs"]
mod callback_aggregates;
#[path = "callback_bindings.rs"]
mod callback_bindings;
#[path = "callback_call_args.rs"]
mod callback_call_args;
#[path = "callback_escapes.rs"]
mod callback_escapes;
#[path = "callback_members.rs"]
mod callback_members;

impl ImportCollector {
    pub(in super::super) fn note_callback_argument(
        &mut self,
        span: oxc_span::Span,
        slot: usize,
        expression: Option<&Expression<'_>>,
        ordinary: &ValueExpression,
        spread: bool,
    ) {
        if expression.is_some_and(callback_members::has_dynamic_member) {
            self.value_flow
                .callbacks
                .dynamic_member_arguments
                .insert((span.start, span.end, slot));
        }
        let value = expression.and_then(|expression| {
            if spread {
                Some(self.callback_escape_value(expression))
            } else {
                self.callback_alternative(expression)
                    .or_else(|| self.callback_aggregate_alternative(expression, ordinary))
            }
        });
        if let Some(value) = value {
            self.value_flow
                .callbacks
                .arguments
                .insert((span.start, span.end, slot), value);
        }
    }

    pub(super) fn callback_escape_value(&self, expression: &Expression<'_>) -> ValueExpression {
        if let Some(value) = self.callback_alternative(expression) {
            return value;
        }
        let ordinary = self.value_expression(expression);
        self.callback_aggregate_alternative(expression, &ordinary)
            .unwrap_or(ordinary)
    }

    pub(super) fn callback_alternative(
        &self,
        expression: &Expression<'_>,
    ) -> Option<ValueExpression> {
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
            Expression::LogicalExpression(value) => ValueExpression::Either(
                self.callback_arm(&value.left),
                self.callback_arm(&value.right),
            ),
            Expression::ComputedMemberExpression(member)
                if write_targets::static_key(&member.expression).is_none() =>
            {
                return Some(self.callback_escape_value(&member.object));
            }
            Expression::AwaitExpression(awaited) => {
                let inner = self.callback_alternative(&awaited.argument).or_else(|| {
                    let ordinary = self.value_expression(&awaited.argument);
                    self.callback_aggregate_alternative(&awaited.argument, &ordinary)
                })?;
                ValueExpression::Awaited(std::sync::Arc::new(inner))
            }
            Expression::SequenceExpression(sequence) => {
                return self.callback_alternative(sequence.expressions.last()?);
            }
            _ => return None,
        };
        Some(value)
    }

    fn callback_arm(&self, expression: &Expression<'_>) -> std::sync::Arc<ValueExpression> {
        std::sync::Arc::new(self.callback_escape_value(expression))
    }
}
