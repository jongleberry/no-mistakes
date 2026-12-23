//! Which continuation key a value hands to whoever receives it.

use super::super::super::literals::unwrap_ast;
use super::cursor::ReturnCursor;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, ChainElement, ConditionalExpression,
    Expression, LogicalExpression, ObjectExpression, ObjectPropertyKind,
};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator};

fn intact_first(keys: impl Iterator<Item = ReturnCursor>) -> Option<ReturnCursor> {
    keys.min_by_key(|key| key.possibly_stripped)
}

impl FlowIndex {
    pub(super) fn capture_return_cursor(&self, value: &Expression<'_>) -> Option<ReturnCursor> {
        self.carried(value, false)
    }

    /// Keep a `const` whose value was computed from the key: returning it
    /// later returns the key, even if the response has changed since.
    pub(in crate::ts::flow) fn remember_carried_key(
        &mut self,
        id: &BindingIdentifier<'_>,
        value: &Expression<'_>,
    ) {
        let position = id.span.start;
        if self.returnable_cursor_aliases.contains_key(&position) {
            return;
        }
        if let Some(key) = self.capture_return_cursor(value) {
            if !key.possibly_stripped {
                self.returnable_cursor_aliases
                    .insert(position, Some(key.call));
            }
        }
    }

    // `input` marks a value that a call receives. Only there does a container
    // hand the key on: a returned object is judged property by property.
    fn carried(&self, value: &Expression<'_>, input: bool) -> Option<ReturnCursor> {
        if self.key_call(value).is_some() {
            return self.bare_key(value);
        }
        match unwrap_ast(value) {
            Expression::TSTypeAssertion(assertion) => self.carried(&assertion.expression, input),
            Expression::AwaitExpression(wait) => self.carried(&wait.argument, input),
            Expression::LogicalExpression(expr) => self.carried_logical(expr, input),
            Expression::ConditionalExpression(expr) => self.carried_conditional(expr, input),
            Expression::TemplateLiteral(template) => self.carried_inputs(&template.expressions),
            Expression::BinaryExpression(expr) if expr.operator == BinaryOperator::Addition => {
                self.carried_inputs([&expr.left, &expr.right])
            }
            Expression::CallExpression(call) => self.carried_call(&call.callee, &call.arguments),
            Expression::NewExpression(new) => self.carried_call(&new.callee, &new.arguments),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => {
                    self.carried_call(&call.callee, &call.arguments)
                }
                _ => None,
            },
            Expression::ObjectExpression(object) if input => self.carried_object(object),
            Expression::ArrayExpression(array) if input => {
                intact_first(array.elements.iter().filter_map(|element| match element {
                    ArrayExpressionElement::SpreadElement(spread) => {
                        self.carried(&spread.argument, true)
                    }
                    other => self.carried(other.as_expression()?, true),
                }))
            }
            _ => None,
        }
    }

    fn carried_inputs<'e, 'a: 'e>(
        &self,
        inputs: impl IntoIterator<Item = &'e Expression<'a>>,
    ) -> Option<ReturnCursor> {
        intact_first(
            inputs
                .into_iter()
                .filter_map(|input| self.carried(input, true)),
        )
    }

    fn carried_object(&self, object: &ObjectExpression<'_>) -> Option<ReturnCursor> {
        self.carried_inputs(object.properties.iter().filter_map(|entry| match entry {
            ObjectPropertyKind::ObjectProperty(prop) => Some(&prop.value),
            ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
            ObjectPropertyKind::MethodProperty(_) => None,
        }))
    }

    // A call hands on what it receives. A function that only closes over the
    // key is not an argument that carries it.
    fn carried_call(
        &self,
        callee: &Expression<'_>,
        arguments: &[Argument<'_>],
    ) -> Option<ReturnCursor> {
        let callee = unwrap_ast(callee);
        if self.timers.global(callee, "Boolean") {
            return None;
        }
        let receiver = callee.as_member_expression().map(|member| member.object());
        let arguments = arguments.iter().filter_map(|argument| match argument {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            other => other.as_expression(),
        });
        self.carried_inputs(receiver.into_iter().chain(arguments))
    }

    fn carried_logical(&self, expr: &LogicalExpression<'_>, input: bool) -> Option<ReturnCursor> {
        if expr.operator == LogicalOperator::And {
            let key = self.carried(&expr.right, input)?;
            return (self.presence_test(&expr.left) == Some((key.call, true))).then_some(key);
        }
        // An absence literal can replace a missing key without changing a
        // key that was present.
        self.absence_literal(&expr.right)
            .then(|| self.carried(&expr.left, input))
            .flatten()
    }

    fn carried_conditional(
        &self,
        expr: &ConditionalExpression<'_>,
        input: bool,
    ) -> Option<ReturnCursor> {
        let then = self.carried(&expr.consequent, input);
        let other = self.carried(&expr.alternate, input);
        match (then, other) {
            (Some(then), Some(other)) => (then.call == other.call).then_some(ReturnCursor {
                call: then.call,
                possibly_stripped: then.possibly_stripped || other.possibly_stripped,
            }),
            (Some(key), None) => (self.absence_literal(&expr.alternate)
                && self.presence_test(&expr.test) == Some((key.call, true)))
            .then_some(key),
            (None, Some(key)) => (self.absence_literal(&expr.consequent)
                && self.presence_test(&expr.test) == Some((key.call, false)))
            .then_some(key),
            (None, None) => None,
        }
    }
}
