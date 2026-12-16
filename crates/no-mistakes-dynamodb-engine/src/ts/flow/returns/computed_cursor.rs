use super::{name, unwrap_ast, Outcomes, ReturnProperty};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::Expression;
use rustc_hash::FxHashSet;

#[derive(Clone, Copy)]
pub(super) struct ComputedCursor {
    call: usize,
    possibly_stripped: bool,
    unread_before_capture: bool,
}

impl FlowIndex {
    pub(in crate::ts::flow) fn finish_expression(&mut self, mut outcome: Outcomes) -> Vec<Binding> {
        let falsy = self.false_outcome(&mut outcome);
        let Some(mut state) = self.join_expression_states(outcome.truthy, falsy) else {
            return Vec::new();
        };
        let items = std::mem::take(&mut state.items);
        self.install_expression_state(state);
        items
    }

    pub(super) fn intact_returned_responses<'a>(
        &self,
        properties: impl Iterator<Item = &'a ReturnProperty>,
    ) -> FxHashSet<usize> {
        properties
            .filter(|property| !property.uncertain)
            .flat_map(|property| &property.bindings)
            .filter_map(|binding| {
                let Binding::Call(call) = *binding else {
                    return None;
                };
                self.mutations
                    .get(&call)
                    .is_none_or(|state| {
                        !state.possible_cursor_strip && state.stripped & CURSOR == 0
                    })
                    .then_some(call)
            })
            .collect()
    }

    pub(super) fn computed_return_cursor(&self, value: &Expression<'_>) -> Option<ComputedCursor> {
        let Expression::ComputedMemberExpression(member) = unwrap_ast(value) else {
            return None;
        };
        if member.static_property_name()? != "LastEvaluatedKey" {
            return None;
        }
        let Binding::Call(call) = self.binding(&name(&member.object)?)? else {
            return None;
        };
        let state = self.mutations.get(&call).copied().unwrap_or_default();
        (state.stripped & CURSOR == 0).then(|| ComputedCursor {
            call,
            possibly_stripped: state.possible_cursor_strip,
            unread_before_capture: self
                .calls
                .get(&call)
                .is_some_and(|response| response.loss.unread & CURSOR != 0),
        })
    }

    pub(super) fn reconcile_computed_cursors<'a>(
        &mut self,
        properties: impl Iterator<Item = &'a ReturnProperty>,
    ) {
        let (intact, uncertain): (Vec<_>, Vec<_>) = properties
            .filter_map(|property| {
                let mut cursor = property.computed_cursor?;
                cursor.possibly_stripped |= property.uncertain;
                Some(cursor)
            })
            .partition(|cursor| !cursor.possibly_stripped);
        for cursor in intact {
            let state = self.mutations.entry(cursor.call).or_default();
            let response = self.calls.entry(cursor.call).or_default();
            state.read |= CURSOR;
            response.token = true;
            if !cursor.unread_before_capture {
                // A deletion during a later property cannot erase the captured value.
                state.removed &= !CURSOR;
                response.loss.unread &= !CURSOR;
            }
        }
        for cursor in uncertain {
            let state = self.mutations.entry(cursor.call).or_default();
            if state.read & CURSOR == 0 {
                state.attempted_cursor_read = true;
                let response = self.calls.entry(cursor.call).or_default();
                response.ambiguous_items |= response.items;
            }
        }
    }
}
