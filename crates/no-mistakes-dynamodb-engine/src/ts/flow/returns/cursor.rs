use super::{unwrap_ast, Outcomes, ReturnProperty};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::Expression;
use oxc_syntax::operator::LogicalOperator;
use rustc_hash::FxHashSet;

#[derive(Clone, Copy)]
pub(in crate::ts::flow) struct ReturnCursor {
    pub(in crate::ts::flow) call: usize,
    pub(in crate::ts::flow) whole: bool,
    pub(in crate::ts::flow) possibly_stripped: bool,
    pub(in crate::ts::flow) helper_loop_return: bool,
}

impl FlowIndex {
    pub(in crate::ts) fn record_pending_cursor_loss(&mut self) {
        if !self.cursor_flow.live {
            return;
        }
        for (call, state) in &self.mutations {
            if !state.owes_key() {
                continue;
            }
            // A transformed return may have no binding. The item read still
            // belongs to this exit, before any later helper can use its key.
            let response = self.calls.entry(*call).or_default();
            response.exit_owes_key = true;
            response.loss.unread |= state.removed & CURSOR;
        }
    }

    pub(in crate::ts::flow) fn cursor_return_value<'a, 's>(
        &self,
        mut value: &'s Expression<'a>,
    ) -> &'s Expression<'a> {
        while let Expression::LogicalExpression(logical) = unwrap_ast(value) {
            if logical.operator != LogicalOperator::Coalesce
                || !self.absence_literal(&logical.right)
            {
                break;
            }
            // An absence literal can replace a missing key without changing a
            // key that was present or mutating the page.
            value = &logical.left;
        }
        value
    }

    pub(in crate::ts::flow) fn finish_expression(&mut self, mut outcome: Outcomes) -> Vec<Binding> {
        let falsy = self.false_outcome(&mut outcome);
        let Some(mut state) = self.join_expression_states(outcome.truthy, falsy) else {
            return Vec::new();
        };
        let items = std::mem::take(&mut state.items);
        self.install_expression_state(state);
        items
    }

    pub(super) fn responses_without_known_cursor_loss<'a>(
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
                    .is_none_or(|state| !state.known_cursor_target && state.stripped & CURSOR == 0)
                    .then_some(call)
            })
            .collect()
    }

    pub(super) fn reconcile_cursors<'a>(
        &mut self,
        properties: impl Iterator<Item = &'a ReturnProperty>,
    ) {
        let (intact, uncertain): (Vec<_>, Vec<_>) = properties
            .flat_map(|property| {
                property.cursors.iter().map(move |cursor| {
                    let mut cursor = *cursor;
                    cursor.possibly_stripped |= property.uncertain;
                    cursor
                })
            })
            .partition(|cursor| !cursor.possibly_stripped);
        for cursor in intact {
            let state = self.mutations.entry(cursor.call).or_default();
            if cursor.helper_loop_return {
                state.pass_key();
                state.removed &= !CURSOR;
                continue;
            }
            let response = self.calls.entry(cursor.call).or_default();
            state.read |= CURSOR;
            state.pending_items = false;
            response.token = true;
            // This projection delivers the captured key on the current path.
            // Loss already recorded on a different path remains a finding.
            state.removed &= !CURSOR;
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
