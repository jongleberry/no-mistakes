//! Lattice state for JS/TS transaction and rollback tracking.
use super::RollbackStatus;
use crate::fx::FxHashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TxState {
    NotInTx,
    InTx,
    Unknown,
}

impl TxState {
    pub(super) fn join(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::Unknown
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct FlowState {
    pub(super) tx: FxHashMap<u32, TxState>,
    pub(super) writes: FxHashMap<(u32, u32), (Option<u32>, RollbackStatus)>,
}

impl FlowState {
    pub(super) fn tx_state(&self, exec: u32) -> TxState {
        self.tx.get(&exec).copied().unwrap_or(TxState::NotInTx)
    }

    pub(super) fn is_in_tx(&self, exec: u32) -> bool {
        self.tx_state(exec) == TxState::InTx
    }

    pub(super) fn apply_tx_begin(&mut self, exec: u32) {
        self.tx.insert(exec, TxState::InTx);
    }

    pub(super) fn apply_tx_rollback(&mut self, exec: u32) {
        self.tx.insert(exec, TxState::NotInTx);
        for (write_exec, status) in self.writes.values_mut() {
            if *write_exec == Some(exec) && *status == RollbackStatus::Pending {
                *status = RollbackStatus::RolledBack;
            }
        }
    }

    pub(super) fn apply_tx_commit(&mut self, exec: u32) {
        self.tx.insert(exec, TxState::NotInTx);
        for (write_exec, status) in self.writes.values_mut() {
            if *write_exec == Some(exec) && *status == RollbackStatus::Pending {
                *status = RollbackStatus::Committed;
            }
        }
    }

    pub(super) fn record_write(&mut self, span: (u32, u32), exec: Option<u32>) {
        self.writes
            .entry(span)
            .and_modify(|(existing_exec, status)| {
                *existing_exec = exec;
                *status = status.join(RollbackStatus::Pending);
            })
            .or_insert((exec, RollbackStatus::Pending));
    }

    pub(super) fn mark_unknown(&mut self) {
        for state in self.tx.values_mut() {
            *state = TxState::Unknown;
        }
        for (write_exec, status) in self.writes.values_mut() {
            if *status == RollbackStatus::Pending {
                *write_exec = None;
            }
        }
    }

    pub(super) fn join(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (None, other) | (other, None) => other,
            (Some(left), Some(right)) => {
                let mut tx = FxHashMap::default();
                for &id in left.tx.keys().chain(right.tx.keys()) {
                    tx.insert(id, left.tx_state(id).join(right.tx_state(id)));
                }
                let mut writes = left.writes;
                for (span, (exec, status)) in right.writes {
                    writes
                        .entry(span)
                        .and_modify(|(_, existing)| *existing = existing.join(status))
                        .or_insert((exec, status));
                }
                Some(Self { tx, writes })
            }
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct ExitStates {
    pub(super) normal: Option<FlowState>,
    pub(super) return_exit: Option<FlowState>,
    pub(super) throw_exit: Option<FlowState>,
    pub(super) break_exits: FxHashMap<Option<String>, FlowState>,
    pub(super) continue_exits: FxHashMap<Option<String>, FlowState>,
}

impl ExitStates {
    pub(super) fn normal_only(state: FlowState) -> Self {
        Self {
            normal: Some(state),
            ..Self::default()
        }
    }

    pub(super) fn for_each_state(&mut self, mut apply: impl FnMut(&mut FlowState)) {
        for state in [
            &mut self.normal,
            &mut self.return_exit,
            &mut self.throw_exit,
        ]
        .into_iter()
        .flatten()
        .chain(self.break_exits.values_mut())
        .chain(self.continue_exits.values_mut())
        {
            apply(state);
        }
    }

    pub(super) fn add_labeled(
        map: &mut FxHashMap<Option<String>, FlowState>,
        label: Option<String>,
        state: FlowState,
    ) {
        match map.remove(&label) {
            Some(existing) => {
                if let Some(joined) = FlowState::join(Some(existing), Some(state)) {
                    map.insert(label, joined);
                }
            }
            None => {
                map.insert(label, state);
            }
        }
    }

    pub(super) fn take_break(&mut self, label: Option<&str>) -> Option<FlowState> {
        self.break_exits.remove(&label.map(str::to_owned))
    }

    pub(super) fn take_continue(&mut self, label: Option<&str>) -> Option<FlowState> {
        self.continue_exits.remove(&label.map(str::to_owned))
    }

    pub(super) fn join(mut self, other: Self) -> Self {
        for (label, state) in other.break_exits {
            Self::add_labeled(&mut self.break_exits, label, state);
        }
        for (label, state) in other.continue_exits {
            Self::add_labeled(&mut self.continue_exits, label, state);
        }
        Self {
            normal: FlowState::join(self.normal, other.normal),
            return_exit: FlowState::join(self.return_exit, other.return_exit),
            throw_exit: FlowState::join(self.throw_exit, other.throw_exit),
            break_exits: self.break_exits,
            continue_exits: self.continue_exits,
        }
    }

    pub(super) fn merge_all_exits(self) -> Option<FlowState> {
        let mut out = FlowState::join(self.normal, self.return_exit);
        out = FlowState::join(out, self.throw_exit);
        for state in self
            .break_exits
            .into_values()
            .chain(self.continue_exits.into_values())
        {
            out = FlowState::join(out, Some(state));
        }
        out
    }
}
