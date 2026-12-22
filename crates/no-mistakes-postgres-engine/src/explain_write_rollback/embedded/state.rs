//! Lattice state for JS/TS transaction and rollback tracking.
use super::RollbackStatus;
use crate::fx::{FxHashMap, FxHashSet};

#[derive(Clone, Default)]
pub(super) struct FlowState {
    pub(super) in_tx: FxHashSet<u32>,
    pub(super) writes: FxHashMap<(u32, u32), (Option<u32>, RollbackStatus)>,
}

impl FlowState {
    pub(super) fn join(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (None, other) | (other, None) => other,
            (Some(mut left), Some(right)) => {
                left.in_tx.retain(|id| right.in_tx.contains(id));
                for (span, (exec, status)) in right.writes {
                    left.writes
                        .entry(span)
                        .and_modify(|(_, existing)| *existing = existing.join(status))
                        .or_insert((exec, status));
                }
                Some(left)
            }
        }
    }

    pub(super) fn apply_tx_rollback(&mut self, exec: u32) {
        self.in_tx.remove(&exec);
        for (write_exec, status) in self.writes.values_mut() {
            if *write_exec == Some(exec) && *status == RollbackStatus::Pending {
                *status = RollbackStatus::RolledBack;
            }
        }
    }

    pub(super) fn apply_tx_commit(&mut self, exec: u32) {
        self.in_tx.remove(&exec);
        for (write_exec, status) in self.writes.values_mut() {
            if *write_exec == Some(exec) && *status == RollbackStatus::Pending {
                *status = RollbackStatus::Committed;
            }
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct ExitStates {
    pub(super) normal: Option<FlowState>,
    pub(super) return_exit: Option<FlowState>,
    pub(super) throw_exit: Option<FlowState>,
    pub(super) break_exit: Option<FlowState>,
    pub(super) continue_exit: Option<FlowState>,
}

impl ExitStates {
    pub(super) fn normal_only(state: FlowState) -> Self {
        Self {
            normal: Some(state),
            ..Self::default()
        }
    }

    pub(super) fn join(self, other: Self) -> Self {
        Self {
            normal: FlowState::join(self.normal, other.normal),
            return_exit: FlowState::join(self.return_exit, other.return_exit),
            throw_exit: FlowState::join(self.throw_exit, other.throw_exit),
            break_exit: FlowState::join(self.break_exit, other.break_exit),
            continue_exit: FlowState::join(self.continue_exit, other.continue_exit),
        }
    }

    pub(super) fn merge_all_exits(self) -> Option<FlowState> {
        let mut out = FlowState::join(self.normal, self.return_exit);
        out = FlowState::join(out, self.throw_exit);
        out = FlowState::join(out, self.break_exit);
        FlowState::join(out, self.continue_exit)
    }
}
