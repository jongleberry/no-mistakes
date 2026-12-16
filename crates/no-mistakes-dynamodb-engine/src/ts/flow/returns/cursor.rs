use super::{name, unwrap_ast, Outcomes, ReturnProperty};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::Expression;
use oxc_syntax::operator::LogicalOperator;
use rustc_hash::FxHashSet;

#[derive(Clone, Copy)]
pub(super) struct ReturnCursor {
    call: usize,
    possibly_stripped: bool,
}

impl FlowIndex {
    pub(in crate::ts) fn record_pending_cursor_loss(&mut self) {
        for (call, state) in &self.mutations {
            if state.pending_items && state.removed & CURSOR != 0 {
                self.calls.entry(*call).or_default().loss.unread |= CURSOR;
            }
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

    pub(super) fn capture_return_cursor(&self, value: &Expression<'_>) -> Option<ReturnCursor> {
        let (call, detached) = match unwrap_ast(value) {
            Expression::StaticMemberExpression(member)
                if member.property.name == "LastEvaluatedKey" =>
            {
                let Binding::Call(call) = self.binding(&name(&member.object)?)? else {
                    return None;
                };
                (call, false)
            }
            Expression::ComputedMemberExpression(member)
                if member.static_property_name()? == "LastEvaluatedKey" =>
            {
                let Binding::Call(call) = self.binding(&name(&member.object)?)? else {
                    return None;
                };
                (call, false)
            }
            Expression::Identifier(id)
                if self
                    .timers
                    .declaration(id)
                    .is_some_and(|position| self.returnable_cursor_aliases.contains(&position)) =>
            {
                let Binding::Token(call) = self.binding(id.name.as_str())? else {
                    return None;
                };
                (call, true)
            }
            _ => return None,
        };
        let state = self.mutations.get(&call).copied().unwrap_or_default();
        (detached || state.stripped & CURSOR == 0).then_some(ReturnCursor {
            call,
            possibly_stripped: !detached && state.possible_cursor_strip,
        })
    }

    pub(super) fn reconcile_cursors<'a>(
        &mut self,
        properties: impl Iterator<Item = &'a ReturnProperty>,
    ) {
        let (intact, uncertain): (Vec<_>, Vec<_>) = properties
            .filter_map(|property| {
                let mut cursor = property.cursor?;
                cursor.possibly_stripped |= property.uncertain;
                Some(cursor)
            })
            .partition(|cursor| !cursor.possibly_stripped);
        for cursor in intact {
            let state = self.mutations.entry(cursor.call).or_default();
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
