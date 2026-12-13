use super::*;
use callback_members::has_dynamic_member;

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

#[derive(Clone, Copy)]
enum Projection {
    Escape,
    Invocation,
}

impl ImportCollector {
    pub(in super::super) fn note_callback_argument(
        &mut self,
        span: oxc_span::Span,
        slot: usize,
        expression: Option<&Expression<'_>>,
        ordinary: &ValueExpression,
        spread: bool,
    ) {
        let key = (span.start, span.end, slot);
        self.note_literal_argument(key, expression, spread);
        if let Some(expr) =
            expression.filter(|expr| has_dynamic_member(expr, Projection::Invocation))
        {
            let selected = self.invocation_value(expr);
            let callbacks = &mut self.value_flow.callbacks;
            callbacks.invocation_arguments.insert(key, selected);
            if has_dynamic_member(expr, Projection::Escape) {
                callbacks.dynamic_member_arguments.insert(key);
            }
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
            self.value_flow.callbacks.arguments.insert(key, value);
        }
    }

    fn note_invocation_binding(&mut self, scope: usize, name: &str, init: &Expression<'_>) {
        if has_dynamic_member(init, Projection::Invocation) {
            let selected = self.invocation_value(init);
            self.value_flow
                .callbacks
                .invocation_bindings
                .entry(scope)
                .or_default()
                .insert(name.to_string(), selected);
        }
    }

    fn invocation_value(&self, expression: &Expression<'_>) -> ValueExpression {
        self.callback_alternative_inner(expression, false, Projection::Invocation)
            .unwrap_or_else(|| self.value_expression(expression))
    }

    pub(super) fn callback_escape_value(&self, expression: &Expression<'_>) -> ValueExpression {
        self.callback_value(expression, false, Projection::Escape)
    }

    fn callback_value(
        &self,
        expression: &Expression<'_>,
        preserve_nullishness: bool,
        projection: Projection,
    ) -> ValueExpression {
        if let Some(value) =
            self.callback_alternative_inner(expression, preserve_nullishness, projection)
        {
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
        self.callback_alternative_inner(expression, false, Projection::Escape)
    }

    fn callback_alternative_inner(
        &self,
        expression: &Expression<'_>,
        preserve_nullishness: bool,
        projection: Projection,
    ) -> Option<ValueExpression> {
        let value = match expressions::unwrap_value_wrappers(expression) {
            Expression::NumericLiteral(value) if preserve_nullishness => {
                ValueExpression::Scalar(value.value != 0.0)
            }
            Expression::BooleanLiteral(value) if preserve_nullishness => {
                ValueExpression::Scalar(value.value)
            }
            Expression::StringLiteral(value) if preserve_nullishness => {
                ValueExpression::Scalar(!value.value.is_empty())
            }
            Expression::ConditionalExpression(value) => ValueExpression::Either(
                self.callback_arm(&value.consequent, preserve_nullishness, projection),
                self.callback_arm(&value.alternate, preserve_nullishness, projection),
            ),
            Expression::LogicalExpression(value)
                if value.operator == oxc_syntax::operator::LogicalOperator::Coalesce =>
            {
                ValueExpression::Nullish(
                    self.callback_arm(&value.left, true, projection),
                    self.callback_arm(&value.right, preserve_nullishness, projection),
                )
            }
            Expression::LogicalExpression(value) => {
                let op = if value.operator == oxc_syntax::operator::LogicalOperator::And {
                    ShortCircuitOperator::And
                } else {
                    ShortCircuitOperator::Or
                };
                if let Expression::BooleanLiteral(left) =
                    expressions::unwrap_value_wrappers(&value.left)
                {
                    let selected = match (op, left.value) {
                        (ShortCircuitOperator::And, true) | (ShortCircuitOperator::Or, false) => {
                            &value.right
                        }
                        _ => &value.left,
                    };
                    return Some(self.callback_value(selected, preserve_nullishness, projection));
                }
                ValueExpression::ShortCircuit(
                    op,
                    self.callback_arm(&value.left, true, projection),
                    self.callback_arm(&value.right, preserve_nullishness, projection),
                )
            }
            Expression::ComputedMemberExpression(member)
                if write_targets::static_key(&member.expression).is_none() =>
            {
                let receiver = self.callback_escape_value(&member.object);
                if matches!(projection, Projection::Invocation) {
                    return Some(ValueExpression::OpaqueMember(std::sync::Arc::new(receiver)));
                }
                if preserve_nullishness {
                    // The receiver is a potential callback source. A missing key
                    // can still produce undefined even when the receiver exists.
                    return Some(ValueExpression::Either(
                        std::sync::Arc::new(receiver),
                        std::sync::Arc::new(ValueExpression::Unknown),
                    ));
                }
                return Some(receiver);
            }
            Expression::AwaitExpression(awaited) => {
                let inner = self
                    .callback_alternative_inner(&awaited.argument, preserve_nullishness, projection)
                    .or_else(|| {
                        let ordinary = self.value_expression(&awaited.argument);
                        self.callback_aggregate_alternative(&awaited.argument, &ordinary)
                    })?;
                ValueExpression::Awaited(std::sync::Arc::new(inner))
            }
            Expression::SequenceExpression(sequence) => {
                return self.callback_alternative_inner(
                    sequence.expressions.last()?,
                    preserve_nullishness,
                    projection,
                );
            }
            _ => return None,
        };
        Some(value)
    }

    fn callback_arm(
        &self,
        expression: &Expression<'_>,
        preserve_nullishness: bool,
        projection: Projection,
    ) -> std::sync::Arc<ValueExpression> {
        std::sync::Arc::new(self.callback_value(expression, preserve_nullishness, projection))
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "callback_alternatives_tests.rs"]
mod tests;
