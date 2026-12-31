//! The continuation key itself: reading it, naming a copy and testing for it.

use super::super::super::{control_flow::name, literals::unwrap_ast};
use super::cursor::ReturnCursor;
use crate::flow_index::{Binding, DerivedCursor, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, MemberExpression};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

fn key_object<'s, 'a>(expr: &'s Expression<'a>) -> Option<&'s Expression<'a>> {
    let member = match unwrap_ast(expr) {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression()?,
        other => other.as_member_expression()?,
    };
    (member.static_property_name()? == "LastEvaluatedKey").then(|| member.object())
}

impl FlowIndex {
    pub(in crate::ts::flow) fn index_cursor_arguments(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) {
        if !self.cursor_flow.live {
            return;
        }
        // A call receiving the mutable response may install a new key.
        for arg in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
            if let Some(Binding::Call(call)) = name(arg).and_then(|id| self.binding(&id)) {
                if let Some(state) = self.mutations.get_mut(&call) {
                    state.cursor_absent = false;
                }
            }
        }
        let Expression::Identifier(id) = &call.callee else {
            return;
        };
        let Some(binding) = self.timers.declaration(id) else {
            return;
        };
        for arg in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
            // Reuse the return-value analysis for object literals so a later
            // property can replace a cursor under the same name.
            let carried_slot = self
                .static_prop_slot(arg)
                .and_then(|slot| self.cursor_flow.keys.get(&slot))
                .cloned()
                .unwrap_or_default();
            let keys = match unwrap_ast(arg) {
                Expression::ObjectExpression(_) => self.carried(arg),
                _ if !carried_slot.is_empty() => Vec::new(),
                _ => self.bare_key(arg).into_iter().collect(),
            };
            let carried_ids = if keys.is_empty() {
                if !carried_slot.is_empty() {
                    carried_slot
                } else {
                    self.exact_carried_keys(arg)
                }
            } else {
                Vec::new()
            };
            for key in keys.into_iter().map(|k| k.call).chain(carried_ids) {
                if self.timers.same_binding_at(key, binding) {
                    let state = self.mutations.entry(key).or_default();
                    if !state.cursor_absent {
                        state.pass_key();
                        self.calls.entry(key).or_default().helper_received_key = true;
                    }
                }
            }
        }
    }

    // Returning a projection can carry cursor data, but a missing projected
    // field says nothing about whether the original key exists.
    pub(in crate::ts::flow) fn exact_key(&self, value: &Expression<'_>) -> Option<usize> {
        let value = self.cursor_return_value(value);
        let key = self.bare_key(value)?;
        (key.whole && !key.possibly_stripped).then_some(key.call)
    }

    // The response whose key `test` asks about, and whether a true test
    // means that the key is there.
    pub(in crate::ts) fn presence_test(&self, test: &Expression<'_>) -> Option<(usize, bool)> {
        match unwrap_ast(test) {
            Expression::UnaryExpression(expr) if expr.operator == UnaryOperator::LogicalNot => {
                let (call, present) = self.presence_test(&expr.argument)?;
                Some((call, !present))
            }
            Expression::BinaryExpression(expr) => {
                let present = match expr.operator {
                    BinaryOperator::Inequality | BinaryOperator::StrictInequality => true,
                    BinaryOperator::Equality | BinaryOperator::StrictEquality => false,
                    _ => return None,
                };
                let key = if self.absence_literal(&expr.right) {
                    &expr.left
                } else if self.absence_literal(&expr.left) {
                    &expr.right
                } else {
                    return None;
                };
                Some((self.exact_key(key)?, present))
            }
            Expression::CallExpression(call)
                if self.timers.global(unwrap_ast(&call.callee), "Boolean") =>
            {
                self.presence_test(call.arguments.first()?.as_expression()?)
            }
            test => Some((self.exact_key(test)?, true)),
        }
    }

    // The response whose key `expr` reads or, as a local, holds or was built
    // from, and whether later writes to the response cannot change it.
    pub(in crate::ts::flow) fn key_call(
        &self,
        expr: &Expression<'_>,
    ) -> Option<(DerivedCursor, bool)> {
        if let Some(object) = key_object(expr) {
            let Binding::Call(call) = self.binding(&name(object)?)? else {
                return None;
            };
            return Some((DerivedCursor { call, whole: true }, false));
        }
        let Expression::Identifier(id) = unwrap_ast(expr) else {
            return None;
        };
        let position = self.timers.declaration(id)?;
        match *self.returnable_cursor_aliases.get(&position)? {
            None => match self.binding(id.name.as_str())? {
                Binding::Token(call) => Some((DerivedCursor { call, whole: true }, true)),
                _ => None,
            },
            // As with a plain alias, an enclosing function's local is not ours.
            Some(alias) => self.declarations[self.function_base..]
                .iter()
                .any(|scope| scope.get(id.name.as_str()) == Some(&(position as usize)))
                .then_some((alias, true)),
        }
    }

    // A field of the key itself, such as `key?.id`. A field of a value that
    // was only computed from the key is something else.
    pub(super) fn key_member(&self, member: &MemberExpression<'_>) -> Vec<ReturnCursor> {
        let object = member.object();
        let is_key = key_object(object).is_some()
            || matches!(unwrap_ast(object), Expression::Identifier(id)
            if self.timers.declaration(id).is_some_and(|position| {
                matches!(self.returnable_cursor_aliases.get(&position), Some(None))
            }));
        if is_key && self.key_call(object).is_some() {
            return self
                .bare_key(object)
                .map(|key| ReturnCursor {
                    whole: false,
                    ..key
                })
                .into_iter()
                .collect();
        }
        unwrap_ast(object)
            .as_member_expression()
            .map_or_else(Vec::new, |member| self.key_member(member))
    }

    pub(super) fn bare_key(&self, expr: &Expression<'_>) -> Option<ReturnCursor> {
        let (DerivedCursor { call, whole }, detached) = self.key_call(expr)?;
        let state = self.mutations.get(&call).copied().unwrap_or_default();
        (detached || state.stripped & CURSOR == 0).then_some(ReturnCursor {
            call,
            whole,
            possibly_stripped: !detached && state.possible_cursor_strip,
            helper_loop_return: false,
        })
    }
}
