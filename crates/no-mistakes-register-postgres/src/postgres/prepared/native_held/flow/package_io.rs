//! `PackageIo` calls, and whether the connection is held for as long as they run.
use super::super::model::{CallIr, NativeLang, Site, SiteKind};
use super::deferrals::Deferrals;
use super::state::State;
use std::collections::BTreeSet;

/// The modules that a function calls through `PackageIo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PackageIo {
    /// The function returns after these calls.
    pub(super) awaited: BTreeSet<String>,
    /// These run in a goroutine, and nothing shows whether the function waits for it.
    pub(super) concurrent: BTreeSet<String>,
}

impl PackageIo {
    pub(super) fn of_call(call: &CallIr) -> Self {
        Self {
            awaited: call.external_modules.iter().cloned().collect(),
            concurrent: BTreeSet::new(),
        }
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.awaited.extend(other.awaited);
        self.concurrent.extend(other.concurrent);
    }

    /// The same calls, as seen by the function whose goroutine makes them.
    fn in_goroutine(mut self) -> Self {
        self.concurrent.append(&mut self.awaited);
        self
    }

    /// The same calls, as seen by the callers of the function that makes them.
    pub(super) fn for_callers(self, deferred: &Deferrals) -> Self {
        if deferred.outside.is_empty() {
            self
        } else {
            self.in_goroutine()
        }
    }

    /// The same calls, as seen by the holders of the connections in `st`. A goroutine that checked
    /// one out itself holds it during the call.
    pub(super) fn for_holders(self, st: &State) -> Self {
        let holds_own = st.deferred.outside.last().is_none_or(|outside| {
            let mut held = st.held.keys();
            held.any(|id| !outside.contains(id))
        });
        if holds_own {
            self
        } else {
            self.in_goroutine()
        }
    }

    /// Records the calls that `call` makes while a connection may be held.
    pub(super) fn record(self, lang: NativeLang, call: &CallIr, st: &State, sites: &mut Vec<Site>) {
        if st.held.is_empty() {
            return;
        }
        let io = self.for_holders(st);
        let external = SiteKind::External {
            modules: io.awaited.iter().cloned().collect(),
            passes_held_pool: false,
        };
        let concurrent = SiteKind::Concurrent {
            modules: io.concurrent.iter().cloned().collect(),
        };
        let kinds = [
            (!io.awaited.is_empty()).then_some(external),
            (!io.concurrent.is_empty()).then_some(concurrent),
        ];
        sites.extend(kinds.into_iter().flatten().map(|kind| Site {
            lang,
            line: call.line,
            callee: call.callee.clone(),
            kind,
        }));
    }
}
