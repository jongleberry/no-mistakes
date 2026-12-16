use super::super::{
    control_flow::name,
    literals::{prop_key_name, unwrap_ast},
};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, ObjectPropertyKind, ReturnStatement};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashSet;

impl Binding {
    pub(super) fn is_response(self) -> bool {
        matches!(self, Self::Call(_) | Self::ResponseAlternatives(_))
    }
}

impl FlowIndex {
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
    pub(super) fn visit_flow_return<'a>(&mut self, stmt: &ReturnStatement<'a>) {
        self.return_response(stmt);
        self.record_batch_return(stmt);
        if let Some(value) = &stmt.argument {
            if !self.forwards_selected_cursor(value) {
                self.visit_expression(value);
            }
        }
        if let Some(paths) = self.batch_paths() {
            paths.break_to(None);
        }
    }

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

    pub(super) fn strip_joined_cursor(&mut self, binding: Binding) {
        let (calls, _) = response_origins(
            &self.response_alternatives,
            binding,
            &mut FxHashSet::default(),
        );
        for call in calls {
            if Some(call) != self.excluded_cursor_origin {
                self.mutations
                    .entry(call)
                    .or_default()
                    .possible_cursor_strip = true;
            }
        }
    }

    fn returned_value(&mut self, value: &Expression<'_>) {
        if let Some(Binding::Call(key)) = name(value).and_then(|id| self.binding(&id)) {
            let response = self.calls.entry(key).or_default();
            response.returned = true;
            if let Some(state) = self.mutations.get(&key) {
                response.loss.unread |= state.removed;
                response.loss.stripped |= state.stripped;
                response.ambiguous_items |= state.possible_cursor_strip && state.read & CURSOR == 0;
            }
        }
    }

    pub(super) fn return_response(&mut self, stmt: &ReturnStatement<'_>) {
        if let Some(value) = &stmt.argument {
            self.returned_value(value);
            if let Expression::ObjectExpression(obj) = value {
                for prop in &obj.properties {
                    if let ObjectPropertyKind::ObjectProperty(p) = prop {
                        self.returned_value(&p.value);
                    }
                }
            }
        }
    }

    fn forwards_selected_cursor(&self, value: &Expression<'_>) -> bool {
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
            let value = unwrap_ast(&prop.value);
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
