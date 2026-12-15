use super::{
    bind_prefix, expressions, Argument, CallExpression, Expression, ImportCollector,
    ValueExpression,
};

impl ImportCollector {
    // Ordinary value flow erases literals, but they suppress defaults.
    pub(super) fn note_literal_argument(
        &mut self,
        key: (u32, u32, usize),
        expression: Option<&Expression<'_>>,
        spread: bool,
    ) {
        if self.collect_call_eligibility
            && !spread
            && expression.is_some_and(|expr| expressions::unwrap_value_wrappers(expr).is_literal())
        {
            self.value_flow.callbacks.defined_literals.insert(key);
        }
    }

    pub(in super::super::super) fn note_callback_arguments(
        &mut self,
        span: oxc_span::Span,
        arguments: &[Argument<'_>],
        ordinary: &[ValueExpression],
    ) {
        self.note_callback_arguments_at(span, 0, arguments, ordinary);
    }

    pub(in super::super::super) fn note_callback_arguments_at(
        &mut self,
        span: oxc_span::Span,
        start_slot: usize,
        arguments: &[Argument<'_>],
        ordinary: &[ValueExpression],
    ) {
        for (slot, (argument, ordinary)) in arguments.iter().zip(ordinary).enumerate() {
            let (expression, spread) = match argument {
                Argument::SpreadElement(spread) => (Some(&spread.argument), true),
                argument => (argument.as_expression(), false),
            };
            self.note_callback_argument(span, start_slot + slot, expression, ordinary, spread);
        }
    }

    pub(in super::super::super) fn note_callback_array_elements(
        &mut self,
        span: oxc_span::Span,
        start_slot: usize,
        elements: &[oxc_ast::ast::ArrayExpressionElement<'_>],
        ordinary: &[ValueExpression],
    ) {
        for (slot, (element, ordinary)) in elements.iter().zip(ordinary).enumerate() {
            let (expression, spread) = match element {
                oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => {
                    (Some(&spread.argument), true)
                }
                element => (element.as_expression(), false),
            };
            self.note_callback_argument(span, start_slot + slot, expression, ordinary, spread);
        }
    }

    pub(in super::super::super) fn note_bound_callback_arguments(
        &mut self,
        call: &CallExpression<'_>,
        prefix: &bind_prefix::BoundPrefix,
        tail: &[Argument<'_>],
        arguments: &[ValueExpression],
    ) {
        if !prefix.leading.is_empty() && prefix.start > 0 {
            if let Argument::SpreadElement(spread) = &call.arguments[prefix.start - 1] {
                if let Expression::ArrayExpression(array) =
                    expressions::unwrap_value_wrappers(&spread.argument)
                {
                    if let Some(elements) = array.elements.get(1..) {
                        if elements.len() == prefix.leading.len() {
                            self.note_callback_array_elements(
                                call.span,
                                0,
                                elements,
                                &prefix.leading,
                            );
                        }
                    }
                }
            }
        }
        self.note_callback_arguments_at(call.span, prefix.leading.len(), tail, arguments);
    }

    pub(in super::super::super) fn note_call_callback_arguments(
        &mut self,
        call: &CallExpression<'_>,
        shifted: Vec<ValueExpression>,
        spread: Option<usize>,
    ) -> (Vec<ValueExpression>, Option<usize>) {
        let rest_args = call.arguments.get(1..).unwrap_or_default();
        if let Some(Argument::SpreadElement(spread)) = call.arguments.first() {
            if let Expression::ArrayExpression(array) =
                expressions::unwrap_value_wrappers(&spread.argument)
            {
                if array.elements.is_empty() {
                    if !matches!(rest_args.first(), Some(Argument::SpreadElement(_))) {
                        let tail_args = rest_args.get(1..).unwrap_or_default();
                        let tail_values: Vec<_> = shifted.into_iter().skip(1).collect();
                        self.note_callback_arguments(call.span, tail_args, &tail_values);
                        let tail_spread = tail_args
                            .iter()
                            .position(|arg| arg.as_expression().is_none());
                        return (tail_values, tail_spread);
                    }
                } else if !matches!(
                    array.elements.first(),
                    Some(oxc_ast::ast::ArrayExpressionElement::SpreadElement(_))
                ) {
                    let tail_elements = array.elements.get(1..).unwrap_or_default();
                    let mut combined = self.array_element_values(tail_elements);
                    let tail_spread = tail_elements.iter().position(|element| {
                        matches!(
                            element,
                            oxc_ast::ast::ArrayExpressionElement::SpreadElement(_)
                        )
                    });
                    let rest_spread = rest_args
                        .iter()
                        .position(|arg| arg.as_expression().is_none())
                        .map(|index| combined.len() + index);
                    self.note_callback_array_elements(call.span, 0, tail_elements, &combined);
                    self.note_callback_arguments_at(call.span, combined.len(), rest_args, &shifted);
                    combined.extend(shifted);
                    return (combined, tail_spread.or(rest_spread));
                }
            }
            self.note_callback_argument(
                call.span,
                0,
                Some(&spread.argument),
                &ValueExpression::Unknown,
                true,
            );
            self.value_flow
                .callbacks
                .spread_arguments
                .insert((call.span.start, call.span.end, 0), false);
            self.note_callback_arguments_at(call.span, 1, rest_args, &shifted);
            let mut combined = Vec::with_capacity(shifted.len() + 1);
            combined.push(ValueExpression::Unknown);
            combined.extend(shifted);
            return (combined, Some(0));
        }
        self.note_callback_arguments(call.span, rest_args, &shifted);
        (shifted, spread.map(|index| index.saturating_sub(1)))
    }

    pub(in super::super::super) fn array_element_values(
        &self,
        elements: &[oxc_ast::ast::ArrayExpressionElement<'_>],
    ) -> Vec<ValueExpression> {
        elements
            .iter()
            .map(|element| {
                if matches!(element, oxc_ast::ast::ArrayExpressionElement::Elision(_)) {
                    return ValueExpression::Undefined;
                }
                element
                    .as_expression()
                    .map_or(ValueExpression::Unknown, |value| {
                        self.value_expression(value)
                    })
            })
            .collect()
    }
}
