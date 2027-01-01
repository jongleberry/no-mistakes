//! Handler and action-invocation fact types.

use super::{RowKey, Target, ValueSource};

#[derive(Clone, Debug)]
pub(crate) struct StateSet {
    pub(crate) state_id: usize,
    pub(crate) line: usize,
    pub(crate) param_path: Option<(usize, Vec<String>)>,
    pub(crate) row_key: Option<RowKey>,
    pub(crate) is_clear: bool,
    pub(crate) is_bool: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ClearKind {
    Unconditional { line: usize },
    ConditionalOnOwnId,
}

#[derive(Clone, Debug)]
pub(crate) struct HandlerRowGuard {
    pub(crate) line: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct HandlerFact {
    pub(crate) line: usize,
    pub(crate) sets: Vec<StateSet>,
    pub(crate) clear_by_state: Vec<(usize, ClearKind)>,
    pub(crate) has_awaited_write: bool,
    pub(crate) is_latest_only_read: bool,
    pub(crate) global_guard_states: Vec<usize>,
    pub(crate) global_guard_transitions: Vec<usize>,
    pub(crate) row_guards: Vec<HandlerRowGuard>,
    pub(crate) wrapped_transition: Option<usize>,
    pub(crate) awaited_helpers: Vec<Target>,
}

impl HandlerFact {
    pub(crate) fn empty(start: u32) -> Self {
        Self {
            line: start as usize,
            sets: Vec::new(),
            clear_by_state: Vec::new(),
            has_awaited_write: false,
            is_latest_only_read: false,
            global_guard_states: Vec::new(),
            global_guard_transitions: Vec::new(),
            row_guards: Vec::new(),
            wrapped_transition: None,
            awaited_helpers: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ActionCall {
    Ref {
        source: ValueSource,
        args: Vec<Option<RowKey>>,
    },
    Inline {
        handler: HandlerFact,
    },
}
