use super::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EventRetention {
    Keep,
    Drop(usize),
    PossibleRollback,
}

#[derive(Default)]
pub(super) struct DoPending {
    active: Option<ActiveDo>,
}

struct ActiveDo {
    do_ord: usize,
    pending: Vec<usize>,
    maybe_committed: Vec<usize>,
}

impl DoPending {
    pub(super) fn push(&mut self, do_ord: usize, index: usize) {
        if self
            .active
            .as_ref()
            .is_none_or(|state| state.do_ord != do_ord)
        {
            self.active = Some(ActiveDo {
                do_ord,
                pending: Vec::new(),
                maybe_committed: Vec::new(),
            });
        }
        if let Some(state) = &mut self.active {
            state.pending.push(index);
        }
    }

    pub(super) fn clear(&mut self) {
        self.active = None;
    }

    pub(super) fn apply_marker(
        &mut self,
        at: usize,
        marker: &super::Marker,
        retention: &mut [EventRetention],
    ) {
        let Some(state) = &mut self.active else {
            return;
        };
        if state.do_ord != marker.order[0] {
            return;
        }
        match &marker.command {
            Command::Commit | Command::CommitAndChain => {
                state.pending.clear();
                state.maybe_committed.clear();
            }
            // Earlier events may have committed, while later events
            // remain eligible for a definite rollback.
            Command::PossibleCommit => {
                state.maybe_committed.append(&mut state.pending);
            }
            Command::Rollback | Command::RollbackAndChain => {
                for index in state.pending.drain(..) {
                    retention[index] = EventRetention::Drop(at);
                }
                for index in state.maybe_committed.drain(..) {
                    retention[index] = EventRetention::PossibleRollback;
                }
            }
            // Keep pending indices eligible if a later definite rollback drops them.
            Command::PossibleRollback => {
                for &index in state.pending.iter().chain(state.maybe_committed.iter()) {
                    retention[index] = EventRetention::PossibleRollback;
                }
            }
            _ => {}
        }
    }
}
