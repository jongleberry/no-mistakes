use super::super::super::literals::unwrap_ast;
use super::replay_state::replay_presence;
pub(super) use super::replay_state::{KeyBinding, ReplayState};
use crate::flow_index::cursor_loop::{CursorExit, KeySlot};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, MemberExpression, Statement};
use oxc_ast_visit::Visit;
use oxc_span::Span;
use rustc_hash::FxHashSet;

pub(super) struct BackEdgeReplay<'a> {
    pub(super) flow: &'a FlowIndex,
    pub(super) tracked: FxHashSet<usize>,
    pub(super) state: ReplayState,
    pub(super) received: FxHashSet<usize>,
    pub(super) dropped: FxHashSet<usize>,
    pub(super) inner_breaks: Vec<Vec<ReplayState>>,
    pub(super) inner_continues: Vec<Vec<ReplayState>>,
    pub(super) unlabeled_breaks: Vec<usize>,
    pub(super) inner_labels: Vec<(String, usize, Option<usize>)>,
    pub(super) pending_labels: Vec<String>,
    pub(super) thrown: Vec<Vec<ReplayState>>,
}

impl BackEdgeReplay<'_> {
    pub(super) fn record_drop_if_unsatisfied(&mut self) {
        if !self.state.live {
            return;
        }
        for &call in &self.tracked {
            if !self.state.passed.contains(&call) && !self.state.absent.contains(&call) {
                self.dropped.insert(call);
            }
        }
    }

    pub(super) fn split_test(&mut self, test: &Expression<'_>) -> (ReplayState, ReplayState) {
        let pres = replay_presence(self.flow, &self.state.keys, test);
        let mut t = self.state.clone();
        let mut f = self.state.clone();
        if let Some((calls, present)) = pres {
            let target = if present {
                &mut f.absent
            } else {
                &mut t.absent
            };
            for call in calls {
                if self.tracked.contains(&call) {
                    target.insert(call);
                }
            }
        }
        self.replay_apply_item_guard(&mut t, test, true);
        self.replay_apply_item_guard(&mut f, test, false);
        (t, f)
    }

    pub(super) fn remove_slot_and_aliases(&mut self, slot: &KeySlot) {
        if let Some(kb) = self.state.keys.remove(slot) {
            if slot.is_cursor_slot() {
                self.state
                    .keys
                    .retain(|other, val| !other.is_cursor_slot() || val.call != kb.call);
            }
        }
    }

    pub(super) fn clear_member_target(&mut self, member: &MemberExpression<'_>) {
        let mut cur = unwrap_ast(member.object());
        let mut last_prop = member
            .static_property_name()
            .and_then(|s| s.as_str())
            .map(str::to_owned);
        let mut computed = last_prop.is_none();
        while let Some(inner) = cur.as_member_expression() {
            if let Some(name) = inner.static_property_name().and_then(|s| s.as_str()) {
                last_prop = Some(name.to_owned());
                computed = false;
            } else {
                last_prop = None;
                computed = true;
            }
            cur = unwrap_ast(inner.object());
        }
        if let Expression::Identifier(id) = cur {
            if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                self.remove_slot_and_aliases(&KeySlot::Var(binding));
                if computed {
                    self.state.keys.retain(|slot, _| slot.binding() != binding);
                } else if let Some(prop) = last_prop {
                    self.remove_slot_and_aliases(&KeySlot::Prop(binding, prop));
                }
            }
        }
    }
}

impl FlowIndex {
    pub(super) fn check_loop_back_edge(
        &mut self,
        loop_span: Span,
        body: &Statement<'_>,
        replay_test: Option<&Expression<'_>>,
        back_edge: &CursorExit,
    ) {
        let range = loop_span.start as usize..loop_span.end as usize;
        let tracked: FxHashSet<usize> = back_edge
            .keys
            .iter()
            .filter(|(slot, _)| slot.is_cursor_slot())
            .flat_map(|(_, calls)| calls.iter().copied())
            .filter(|call| {
                range.contains(call) && back_edge.mutations.get(call).is_some_and(|f| f.owes_key())
            })
            .collect();
        for (&call, fields) in &back_edge.mutations {
            if range.contains(&call) && fields.owes_key() && !tracked.contains(&call) {
                self.calls.entry(call).or_default().exit_owes_key = true;
            }
        }
        if tracked.is_empty() {
            return;
        }
        let keys = back_edge
            .keys
            .iter()
            .filter_map(|(slot, calls)| {
                let [call] = calls.as_slice() else {
                    return None;
                };
                (slot.is_cursor_slot() && tracked.contains(call))
                    .then(|| (slot.clone(), KeyBinding::exact(*call)))
            })
            .collect();
        let mut replay = BackEdgeReplay {
            flow: self,
            tracked: tracked.clone(),
            state: ReplayState {
                keys,
                live: true,
                ..ReplayState::default()
            },
            received: FxHashSet::default(),
            dropped: FxHashSet::default(),
            inner_breaks: Vec::new(),
            inner_continues: Vec::new(),
            unlabeled_breaks: Vec::new(),
            inner_labels: Vec::new(),
            pending_labels: Vec::new(),
            thrown: Vec::new(),
        };
        if let Some(test) = replay_test {
            replay.visit_expression(test);
        }
        replay.visit_statement(body);
        replay.record_drop_if_unsatisfied();
        let (received, dropped) = (replay.received, replay.dropped);
        for call in tracked {
            if dropped.contains(&call) {
                self.calls.entry(call).or_default().exit_owes_key = true;
            } else if received.contains(&call) {
                self.calls.entry(call).or_default().helper_received_key = true;
            }
        }
    }
}
