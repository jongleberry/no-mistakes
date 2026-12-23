//! Flow events on candidate transaction handles.
//!
//! The base pass knows nothing about factories. These extra passes assume every
//! awaited call result is a handle that is in a transaction when returned, once
//! with disposal rolling back and once without. The rule reads them only for a
//! binding whose call resolves to a configured factory.
use super::flow::analyzer;
use super::handles::{self, Handles};
use super::{EmbeddedExplainRollback, RollbackStatus};
use crate::embedded::EmbeddedSqlCall;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Program;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryHandleRollback {
    /// Start of the call that returned the handle.
    pub factory_span: (u32, u32),
    /// Properties of the handle that SQL ran through; each must be its client.
    pub client_properties: Vec<String>,
    /// Status when disposing the handle is not known to roll back.
    pub explicit: RollbackStatus,
    /// Status when disposing the handle rolls back. A copy of `explicit` when no
    /// configured factory has `rollbackOnDispose`.
    pub on_dispose: RollbackStatus,
}

pub(super) struct HandleMode<'a> {
    pub(super) handles: &'a Handles,
    pub(super) dispose_rolls_back: bool,
    /// Analyzer binding id to handle binding start.
    pub(super) ids: FxHashMap<u32, u32>,
    /// Handles with an event that could not be read.
    pub(super) unproven: FxHashSet<u32>,
    writes: FxHashMap<(u32, u32), (u32, RollbackStatus)>,
}

impl HandleMode<'_> {
    pub(super) fn record(
        &mut self,
        span: (u32, u32),
        exec: Option<u32>,
        in_transaction: bool,
        status: RollbackStatus,
    ) {
        let Some(&handle) = exec.and_then(|exec| self.ids.get(&exec)) else {
            return;
        };
        let status = match status {
            RollbackStatus::RolledBack if !in_transaction => RollbackStatus::Pending,
            status => status,
        };
        self.writes.insert(span, (handle, status));
    }

    fn finish(self) -> FxHashMap<(u32, u32), (u32, RollbackStatus)> {
        let mut writes = self.writes;
        for (handle, status) in writes.values_mut() {
            let lost = self.unproven.contains(handle) || self.handles.by_binding[handle].escaped;
            if lost && *status == RollbackStatus::RolledBack {
                *status = RollbackStatus::Pending;
            }
        }
        writes
    }
}

/// Run the handle passes and attach their verdicts to the base results.
pub(super) fn attach(
    program: &Program<'_>,
    call_map: &FxHashMap<(u32, u32), &EmbeddedSqlCall>,
    results: &mut [EmbeddedExplainRollback],
    dispose: bool,
) {
    let handles = handles::collect(program);
    if handles.by_binding.is_empty() {
        return;
    }
    let run = |dispose_rolls_back| {
        let mode = HandleMode {
            handles: &handles,
            dispose_rolls_back,
            ids: FxHashMap::default(),
            unproven: FxHashSet::default(),
            writes: FxHashMap::default(),
        };
        let mut analyzer = analyzer(program, call_map, Some(mode));
        analyzer.analyze_body(&program.body, None);
        analyzer.handles.map(HandleMode::finish).unwrap_or_default()
    };
    let explicit = run(false);
    // Without a disposing factory the second verdict is never read.
    let on_dispose = if dispose { run(true) } else { explicit.clone() };
    for result in results {
        let (Some(&(binding, explicit)), Some(&(_, on_dispose))) = (
            explicit.get(&result.call_span),
            on_dispose.get(&result.call_span),
        ) else {
            continue;
        };
        let handle = &handles.by_binding[&binding];
        result.factory_handle = Some(FactoryHandleRollback {
            factory_span: handle.factory_span,
            client_properties: handle.client_properties.iter().cloned().collect(),
            explicit,
            on_dispose,
        });
    }
}
