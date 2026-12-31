use super::super::super::literals::unwrap_ast;
use super::item_guard::{matched_item_root, walk_item_guard};
use super::matched_items::{find_receiver, for_of_target_bindings, items_member_ident};
use super::replay::BackEdgeReplay;
use super::replay_state::{KeyBinding, ReplayState};
use crate::flow_index::cursor_loop::KeySlot;
use oxc_ast::ast::{Expression, ForStatementLeft};

impl BackEdgeReplay<'_> {
    pub(super) fn replay_items_source(&self, expr: &Expression<'_>) -> Option<usize> {
        let id = items_member_ident(expr)?;
        let binding = self.flow.timers.declaration(id)?;
        let kb = self
            .state
            .keys
            .get(&KeySlot::Prop(binding, "LastEvaluatedKey".to_owned()))?;
        kb.exact.then_some(kb.call)
    }

    pub(super) fn replay_bind_for_of_items(
        &mut self,
        left: &ForStatementLeft<'_>,
        right: &Expression<'_>,
    ) {
        let Some(call) = self.replay_items_source(right) else {
            return;
        };
        for b in for_of_target_bindings(self.flow, left) {
            self.state
                .keys
                .insert(KeySlot::MatchedItem(b), KeyBinding::exact(call));
        }
    }

    pub(super) fn replay_bind_item_init(&mut self, binding: u32, init: &Expression<'_>) {
        if !self.flow.cursor_flow.can_track(binding) {
            return;
        }
        if let Some(call) = find_receiver(init).and_then(|obj| self.replay_items_source(obj)) {
            self.state
                .keys
                .insert(KeySlot::PendingItem(binding), KeyBinding::exact(call));
            return;
        }
        if let Expression::Identifier(id) = unwrap_ast(init) {
            if let Some(src) = self.flow.timers.declaration(id) {
                if let Some(kb) = self.state.keys.get(&KeySlot::MatchedItem(src)).cloned() {
                    self.state.keys.insert(KeySlot::MatchedItem(binding), kb);
                } else if let Some(kb) = self.state.keys.get(&KeySlot::PendingItem(src)).cloned() {
                    self.state.keys.insert(KeySlot::PendingItem(binding), kb);
                }
            }
        }
    }

    pub(super) fn replay_apply_item_guard(
        &self,
        state: &mut ReplayState,
        test: &Expression<'_>,
        consequent: bool,
    ) {
        walk_item_guard(self.flow, test, consequent, &mut |b, keep| {
            if keep {
                if let Some(kb) = state.keys.remove(&KeySlot::PendingItem(b)) {
                    state.keys.insert(KeySlot::MatchedItem(b), kb);
                }
            } else {
                state.keys.remove(&KeySlot::PendingItem(b));
                state.keys.remove(&KeySlot::MatchedItem(b));
            }
        });
    }

    pub(super) fn replay_matched_item_calls(&self, expr: &Expression<'_>) -> Vec<usize> {
        matched_item_root(expr)
            .and_then(|id| self.flow.timers.declaration(id))
            .and_then(|b| self.state.keys.get(&KeySlot::MatchedItem(b)))
            .map(|kb| kb.call)
            .into_iter()
            .collect()
    }
}
