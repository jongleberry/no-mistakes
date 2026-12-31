//! Which continuation keys a value hands to whoever receives it.

use super::super::super::literals::{prop_key_name, unwrap_ast};
use super::cursor::ReturnCursor;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ChainElement, ConditionalExpression, Expression,
    LogicalExpression, ObjectExpression, ObjectPropertyKind,
};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator};

// The last writer of each property name, so a later one replaces its keys.
type Entries = Vec<(Option<String>, Vec<ReturnCursor>)>;

// A property that cannot be named may replace any earlier one.
fn may_overwrite(entries: &mut Entries) {
    for key in entries.iter_mut().flat_map(|(_, keys)| keys) {
        key.possibly_stripped = true;
    }
}

impl FlowIndex {
    pub(in crate::ts::flow) fn carried(&self, value: &Expression<'_>) -> Vec<ReturnCursor> {
        let loop_calls = self.carried_loop_return_keys(value);
        if !loop_calls.is_empty() {
            return loop_calls
                .into_iter()
                .map(|call| ReturnCursor {
                    call,
                    whole: true,
                    possibly_stripped: false,
                    helper_loop_return: true,
                })
                .collect();
        }
        if self.key_call(value).is_some() {
            return self.bare_key(value).into_iter().collect();
        }
        match unwrap_ast(value) {
            Expression::TSTypeAssertion(assertion) => self.carried(&assertion.expression),
            Expression::AwaitExpression(wait) => self.carried(&wait.argument),
            Expression::LogicalExpression(expr) => self.carried_logical(expr),
            Expression::ConditionalExpression(expr) => self.carried_conditional(expr),
            Expression::TemplateLiteral(template) => self.carried_all(&template.expressions),
            Expression::BinaryExpression(expr) if expr.operator == BinaryOperator::Addition => {
                self.carried_all([&expr.left, &expr.right])
            }
            Expression::CallExpression(call) => self.carried_call(&call.callee, &call.arguments),
            Expression::NewExpression(new) => self.carried_call(&new.callee, &new.arguments),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => {
                    self.carried_call(&call.callee, &call.arguments)
                }
                other => other
                    .as_member_expression()
                    .map_or_else(Vec::new, |member| self.key_member(member)),
            },
            Expression::ObjectExpression(object) => {
                let mut entries = Entries::new();
                self.object_entries(object, &mut entries);
                entries.into_iter().flat_map(|(_, keys)| keys).collect()
            }
            Expression::ArrayExpression(array) => array
                .elements
                .iter()
                .flat_map(|element| match element {
                    ArrayExpressionElement::SpreadElement(spread) => self.carried(&spread.argument),
                    other => other
                        .as_expression()
                        .map_or_else(Vec::new, |item| self.carried(item)),
                })
                .collect(),
            other => other
                .as_member_expression()
                .map_or_else(Vec::new, |member| self.key_member(member)),
        }
    }

    fn carried_all<'e, 'a: 'e>(
        &self,
        parts: impl IntoIterator<Item = &'e Expression<'a>>,
    ) -> Vec<ReturnCursor> {
        parts
            .into_iter()
            .flat_map(|part| self.carried(part))
            .collect()
    }

    fn object_entries(&self, object: &ObjectExpression<'_>, entries: &mut Entries) {
        for entry in &object.properties {
            let (key, value) = match entry {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Expression::ObjectExpression(source) = unwrap_ast(&spread.argument) {
                        self.object_entries(source, entries);
                        continue;
                    }
                    (None, Some(&spread.argument))
                }
                ObjectPropertyKind::ObjectProperty(prop) => {
                    (prop_key_name(&prop.key), Some(&prop.value))
                }
                ObjectPropertyKind::MethodProperty(method) => (prop_key_name(&method.key), None),
            };
            match &key {
                Some(name) => entries.retain(|(other, _)| other.as_ref() != Some(name)),
                None => may_overwrite(entries),
            }
            if let Some(value) = value {
                entries.push((key, self.carried(value)));
            }
        }
    }

    // A call hands on what it receives. A function that only closes over the
    // key is not an argument that carries it.
    fn carried_call(&self, callee: &Expression<'_>, args: &[Argument<'_>]) -> Vec<ReturnCursor> {
        let callee = unwrap_ast(callee);
        if self.timers.global(callee, "Boolean") {
            return Vec::new();
        }
        let receiver = callee.as_member_expression().map(|member| member.object());
        let args = args.iter().filter_map(|argument| match argument {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            other => other.as_expression(),
        });
        self.carried_all(receiver.into_iter().chain(args))
    }

    fn carried_logical(&self, expr: &LogicalExpression<'_>) -> Vec<ReturnCursor> {
        // `||` and `??` keep a present key, whatever replaces a missing one.
        if expr.operator != LogicalOperator::And {
            return self.carried(&expr.left);
        }
        let tested = self
            .carried_presence_tests(&expr.left)
            .or_else(|| self.presence_test(&expr.left).map(|(c, p)| (vec![c], p)));
        let mut keys = self.carried(&expr.right);
        keys.retain(|key| {
            tested
                .as_ref()
                .is_some_and(|(calls, present)| *present && calls.contains(&key.call))
        });
        keys
    }

    // A key must be there whenever its response has one: in both arms, or in
    // the arm that a test of that same key picks when it is present.
    fn carried_conditional(&self, expr: &ConditionalExpression<'_>) -> Vec<ReturnCursor> {
        let then = self.carried(&expr.consequent);
        let other = self.carried(&expr.alternate);
        let tested = self
            .carried_presence_tests(&expr.test)
            .or_else(|| self.presence_test(&expr.test).map(|(c, p)| (vec![c], p)));
        let matches = |call: usize, want: bool| {
            tested
                .as_ref()
                .is_some_and(|(calls, present)| *present == want && calls.contains(&call))
        };
        let mut keys = Vec::new();
        for key in &then {
            if let Some(twin) = other.iter().find(|twin| twin.call == key.call) {
                keys.push(ReturnCursor {
                    call: key.call,
                    whole: key.whole && twin.whole,
                    possibly_stripped: key.possibly_stripped || twin.possibly_stripped,
                    helper_loop_return: key.helper_loop_return && twin.helper_loop_return,
                });
            } else if matches(key.call, true) {
                keys.push(*key);
            }
        }
        keys.extend(other.into_iter().filter(|key| {
            matches(key.call, false) && then.iter().all(|twin| twin.call != key.call)
        }));
        keys
    }
}
