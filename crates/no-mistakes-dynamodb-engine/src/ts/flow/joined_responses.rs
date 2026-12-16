use super::super::{
    control_flow::name,
    literals::{prop_key_name, unwrap_ast},
};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use rustc_hash::FxHashSet;

impl Binding {
    pub(super) fn is_response(self) -> bool {
        matches!(self, Self::Call(_) | Self::ResponseAlternatives(_))
    }
}

impl FlowIndex {
    pub(in crate::ts) fn merge_function_var_response(&mut self, name: &str) {
        if self.scopes.len() == self.function_base + 1 {
            return;
        }
        let previous = self.scopes[self.function_base].get(name).copied().flatten();
        let value = self.binding(name);
        if previous != value {
            // A nested initializer may be skipped. Keep both possible response
            // origins on the function scope and the precise value in the block.
            let reaching = if self.conditional_depth == 0 && self.current.is_none() {
                value
            } else {
                self.join_response_bindings(previous, value)
            };
            self.scopes[self.function_base].insert(name.to_owned(), reaching);
        }
    }

    pub(in crate::ts) fn widen_nested_response_assignment(
        &mut self,
        id: &str,
        value: Option<Binding>,
    ) {
        let Some(owner) = self.enclosing_binding_scope(id) else {
            return;
        };
        let previous = self.scopes[owner].get(id).copied().flatten();
        if matches!(previous, Some(Binding::ResponseAlternatives(_))) && previous != value {
            // The write might survive a conditional block. Keep it as an
            // alternative on the declaring scope and the exact value locally.
            let joined = self.join_response_bindings(previous, value);
            self.scopes[owner].insert(id.to_owned(), joined);
        }
    }
}

impl FlowIndex {
    pub(in crate::ts) fn join_response_bindings(
        &mut self,
        left: Option<Binding>,
        right: Option<Binding>,
    ) -> Option<Binding> {
        let left = left.filter(|binding| binding.is_response());
        let right = right.filter(|binding| binding.is_response());
        let (first, second) = match (left, right) {
            (Some(first), second) => (first, second),
            (None, Some(first)) => (first, None),
            (None, None) => return None,
        };
        // Share prior alternatives instead of copying the full list at each join.
        let index = self.response_alternatives.len();
        self.response_alternatives.push((first, second));
        Some(Binding::ResponseAlternatives(index))
    }

    pub(super) fn flag_ambiguous_items(&mut self, binding: Binding) {
        let (calls, _) = response_origins(
            &self.response_alternatives,
            binding,
            &mut self.visited_ambiguous_items,
        );
        for call in calls {
            self.calls.entry(call).or_default().ambiguous_items = true;
        }
    }

    pub(super) fn strip_joined_cursor(&mut self, binding: Binding, known_target: bool) {
        let (calls, _) = response_origins(
            &self.response_alternatives,
            binding,
            &mut FxHashSet::default(),
        );
        for call in calls {
            if Some(call) != self.excluded_cursor_origin {
                let state = self.mutations.entry(call).or_default();
                state.possible_cursor_strip = true;
                state.known_cursor_target |= known_target;
                state.cursor_absent = false;
                state.cursor_handled_at_join = false;
            }
        }
    }

    pub(super) fn forwards_selected_cursor(&self, value: &Expression<'_>) -> bool {
        if self.response_alternatives.is_empty() {
            return false;
        }
        let Expression::ObjectExpression(object) = unwrap_ast(value) else {
            return false;
        };
        let mut keys = FxHashSet::default();
        let mut selected = None;
        let mut items = false;
        let mut cursor = false;
        // A plain projection preserves both fields of the same selected
        // response. Reject property expressions that can change the selection.
        for entry in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                return false;
            };
            if prop.key.is_computed()
                || !prop_key_name(&prop.key).is_some_and(|key| keys.insert(key))
            {
                return false;
            }
            let value = unwrap_ast(self.cursor_return_value(&prop.value));
            if value.is_literal() {
                continue;
            }
            let Expression::StaticMemberExpression(member) = value else {
                return false;
            };
            let Some(response @ Binding::ResponseAlternatives(_)) =
                name(&member.object).and_then(|id| self.binding(&id))
            else {
                return false;
            };
            if selected.get_or_insert(response) != &response {
                return false;
            }
            items |= member.property.name == "Items";
            cursor |= member.property.name == "LastEvaluatedKey";
        }
        items
            && cursor
            && selected.is_some_and(|binding| {
                let (calls, complete) = response_origins(
                    &self.response_alternatives,
                    binding,
                    &mut FxHashSet::default(),
                );
                complete
                    && calls.into_iter().all(|call| {
                        self.mutations.get(&call).is_none_or(|state| {
                            !state.possible_cursor_strip && state.stripped & CURSOR == 0
                        })
                    })
            })
    }
}

fn response_origins(
    alternatives: &[(Binding, Option<Binding>)],
    binding: Binding,
    visited: &mut FxHashSet<usize>,
) -> (FxHashSet<usize>, bool) {
    let mut calls = FxHashSet::default();
    let mut complete = true;
    let mut pending = vec![binding];
    while let Some(binding) = pending.pop() {
        match binding {
            Binding::ResponseAlternatives(index) if visited.insert(index) => {
                let (first, second) = alternatives[index];
                pending.push(first);
                pending.extend(second);
                complete &= second.is_some();
            }
            Binding::Call(call) => {
                calls.insert(call);
            }
            _ => {}
        }
    }
    (calls, complete)
}
