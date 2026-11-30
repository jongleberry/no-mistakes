use super::*;

#[path = "callback_aggregates.rs"]
mod callback_aggregates;
#[path = "callback_members.rs"]
mod callback_members;

impl ImportCollector {
    pub(super) fn note_callback_binding(
        &mut self,
        declarator: &VariableDeclarator<'_>,
        init: &Expression<'_>,
        ordinary: &ValueExpression,
        mutable: bool,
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
            self.callback_alternative(init)
                .or_else(|| self.callback_aggregate_alternative(init, ordinary))
                .or_else(|| (mutable && may_carry_callback(ordinary)).then(|| ordinary.clone())),
        ) {
            self.value_flow
                .callbacks
                .bindings
                .entry(scope)
                .or_default()
                .insert(binding.name.to_string(), value);
        }
    }

    pub(in super::super) fn note_callback_arguments(
        &mut self,
        span: oxc_span::Span,
        arguments: &[Argument<'_>],
        ordinary: &[ValueExpression],
    ) {
        for (slot, (argument, ordinary)) in arguments.iter().zip(ordinary).enumerate() {
            let (expression, spread) = match argument {
                Argument::SpreadElement(spread) => (Some(&spread.argument), true),
                argument => (argument.as_expression(), false),
            };
            self.note_callback_argument(span, slot, expression, ordinary, spread);
        }
    }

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

    pub(in super::super::super) fn note_callback_escape(
        &mut self,
        offset: u32,
        expression: &Expression<'_>,
    ) {
        self.note_callback_value(offset, expression, false);
    }

    pub(in super::super::super) fn note_callback_store(
        &mut self,
        offset: u32,
        expression: &Expression<'_>,
    ) {
        let opaque = match expressions::unwrap_value_wrappers(expression) {
            Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
                matches!(property, ObjectPropertyKind::SpreadProperty(spread)
                    if !matches!(expressions::unwrap_value_wrappers(&spread.argument), Expression::ObjectExpression(_)))
            }),
            Expression::Identifier(_) | Expression::StaticMemberExpression(_) => false,
            Expression::ComputedMemberExpression(member) => {
                write_targets::static_key(&member.expression).is_none()
            }
            expression => !expression.is_literal(),
        };
        self.note_callback_value(offset, expression, opaque);
    }

    fn note_callback_value(&mut self, offset: u32, expression: &Expression<'_>, opaque: bool) {
        if !self.collect_value_flow
            || self
                .unreachable_value_binding_after
                .is_some_and(|cutoff| offset >= cutoff)
        {
            return;
        }
        let value = self.callback_escape_value(expression);
        if opaque || may_carry_callback(&value) {
            self.value_flow
                .callbacks
                .escapes
                .entry(self.current_function_id())
                .or_default()
                .push(CallbackEscape {
                    offset,
                    line: super::super::import_line_at(&self.line_starts, offset as usize),
                    value,
                    opaque,
                });
        }
    }

    fn callback_escape_value(&self, expression: &Expression<'_>) -> ValueExpression {
        if let Some(value) = self.callback_alternative(expression) {
            return value;
        }
        let ordinary = self.value_expression(expression);
        self.callback_aggregate_alternative(expression, &ordinary)
            .unwrap_or(ordinary)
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
            Expression::LogicalExpression(value) => ValueExpression::Either(
                self.callback_arm(&value.left),
                self.callback_arm(&value.right),
            ),
            Expression::ComputedMemberExpression(member)
                if write_targets::static_key(&member.expression).is_none() =>
            {
                return Some(self.callback_escape_value(&member.object));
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

fn may_carry_callback(value: &ValueExpression) -> bool {
    matches!(
        value,
        ValueExpression::Named { .. }
            | ValueExpression::Callable(_)
            | ValueExpression::Member(..)
            | ValueExpression::Object(..)
            | ValueExpression::Array(_)
            | ValueExpression::Either(..)
            | ValueExpression::Nullish(..)
            | ValueExpression::Default(..)
            | ValueExpression::Call(..)
    )
}
