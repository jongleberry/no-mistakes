use super::super::super::literals::unwrap_ast;
use super::replay_args::replay_presence;
use crate::flow_index::cursor_loop::CursorExit;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;
use oxc_span::Span;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Default)]
pub(super) struct ReplayState {
    /// binding_id -> (call_span, exact_key). Only `exact_key == true` entries
    /// participate in presence tests; object literals carrying a key have
    /// `exact_key == false`.
    pub(super) keys: FxHashMap<u32, (usize, bool)>,
    pub(super) passed: FxHashSet<usize>,
    pub(super) absent: FxHashSet<usize>,
    pub(super) live: bool,
}

impl ReplayState {
    pub(super) fn join_with(&mut self, other: Self, tracked: &FxHashSet<usize>) {
        match (self.live, other.live) {
            (true, false) | (false, false) => {}
            (false, true) => *self = other,
            (true, true) => {
                let mut keys = FxHashMap::default();
                for (&b, &(call, exact)) in &self.keys {
                    if let Some(&(oc, oe)) = other.keys.get(&b) {
                        if oc == call {
                            keys.insert(b, (call, exact && oe));
                        }
                    } else if other.absent.contains(&call) {
                        keys.insert(b, (call, exact));
                    }
                }
                for (b, (call, exact)) in other.keys {
                    if !keys.contains_key(&b)
                        && !self.keys.contains_key(&b)
                        && self.absent.contains(&call)
                    {
                        keys.insert(b, (call, exact));
                    }
                }
                let mut passed = FxHashSet::default();
                let mut absent = FxHashSet::default();
                for &call in tracked {
                    let s_abs = self.absent.contains(&call);
                    let o_abs = other.absent.contains(&call);
                    let s_ok = self.passed.contains(&call) || s_abs;
                    let o_ok = other.passed.contains(&call) || o_abs;
                    if s_abs && o_abs {
                        absent.insert(call);
                    } else if s_ok && o_ok {
                        passed.insert(call);
                    }
                }
                self.keys = keys;
                self.passed = passed;
                self.absent = absent;
            }
        }
    }
}

pub(super) struct BackEdgeReplay<'a> {
    pub(super) flow: &'a FlowIndex,
    pub(super) tracked: FxHashSet<usize>,
    pub(super) state: ReplayState,
    pub(super) received: FxHashSet<usize>,
    pub(super) dropped: FxHashSet<usize>,
    pub(super) inner_loop_depth: usize,
    pub(super) inner_switch_depth: usize,
    pub(super) inner_breaks: Vec<Vec<ReplayState>>,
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
        if let Some((call, present)) = pres {
            if self.tracked.contains(&call) {
                if present {
                    f.absent.insert(call);
                } else {
                    t.absent.insert(call);
                }
            }
        }
        (t, f)
    }

    pub(super) fn clear_member(&mut self, object: &Expression<'_>) {
        let mut cur = unwrap_ast(object);
        while let Some(member) = cur.as_member_expression() {
            cur = unwrap_ast(member.object());
        }
        if let Expression::Identifier(id) = cur {
            if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                self.state.keys.remove(&binding);
            }
        }
    }

    pub(super) fn run_inner_loop(
        &mut self,
        body: &Statement<'_>,
        test: Option<&Expression<'_>>,
        zero_trip: bool,
    ) {
        let mut skipped = None;
        if let Some(test) = test {
            self.visit_expression(test);
            let (enter, skip) = self.split_test(test);
            if zero_trip {
                skipped = Some(skip);
            }
            self.state = enter;
        } else if zero_trip {
            skipped = Some(self.state.clone());
        }
        self.inner_loop_depth += 1;
        self.inner_breaks.push(Vec::new());
        self.visit_statement(body);
        self.inner_loop_depth -= 1;
        let breaks = self.inner_breaks.pop().unwrap_or_default();
        if let Some(skip) = skipped {
            self.state.join_with(skip, &self.tracked);
        }
        for brk in breaks {
            self.state.join_with(brk, &self.tracked);
        }
    }
}

impl FlowIndex {
    pub(super) fn check_loop_back_edge(
        &mut self,
        loop_span: Span,
        body: &Statement<'_>,
        back_edge: &CursorExit,
    ) {
        let range = loop_span.start as usize..loop_span.end as usize;
        let tracked: FxHashSet<usize> = back_edge
            .keys
            .values()
            .copied()
            .filter(|call| {
                range.contains(call) && back_edge.mutations.get(call).is_some_and(|f| f.owes_key())
            })
            .collect();
        if tracked.is_empty() {
            return;
        }
        let keys = back_edge
            .keys
            .iter()
            .filter(|(_, call)| tracked.contains(call))
            .map(|(&b, &call)| (b, (call, true)))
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
            inner_loop_depth: 0,
            inner_switch_depth: 0,
            inner_breaks: Vec::new(),
            thrown: Vec::new(),
        };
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
