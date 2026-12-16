use super::{name, unwrap_ast, ReturnProperty};
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::Expression;

#[derive(Clone, Copy)]
pub(super) struct ComputedCursor {
    call: usize,
    possibly_stripped: bool,
    unread_before_capture: bool,
}

impl FlowIndex {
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
