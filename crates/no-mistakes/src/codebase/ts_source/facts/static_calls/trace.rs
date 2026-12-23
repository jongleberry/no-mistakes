//! Where an alias leads, when aliases lead back to each other.
//!
//! A name in a cycle first answers with what is known of it so far, and the
//! trace repeats until nothing changes. Only then is any origin kept, so none
//! comes from a trace that a cycle cut short, and a kept name is not traced
//! again.

use super::bindings::Bindings;
use super::origin::Origin;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_semantic::SymbolId;

#[derive(Default)]
pub(super) struct Traces {
    settled: FxHashMap<SymbolId, Origin>,
    /// What the running trace knows so far.
    so_far: FxHashMap<SymbolId, Origin>,
    /// Names this round of the running trace has reached.
    reached: FxHashSet<SymbolId>,
    running: bool,
    changed: bool,
}

impl Bindings<'_, '_> {
    /// The origin of `symbol`, which `trace` reads from what it is bound to.
    pub(super) fn traced(
        &mut self,
        symbol: SymbolId,
        mut trace: impl FnMut(&mut Self) -> Origin,
    ) -> Origin {
        if let Some(origin) = self.traces.settled.get(&symbol) {
            return origin.clone();
        }
        if self.traces.running {
            return self.reach(symbol, &mut trace);
        }
        self.traces.running = true;
        let origin = loop {
            self.traces.reached.clear();
            self.traces.changed = false;
            let origin = self.reach(symbol, &mut trace);
            if !self.traces.changed {
                break origin;
            }
        };
        self.traces.running = false;
        self.traces.settled.extend(self.traces.so_far.drain());
        origin
    }

    /// One round's visit of `symbol`.
    fn reach(&mut self, symbol: SymbolId, trace: &mut impl FnMut(&mut Self) -> Origin) -> Origin {
        if !self.traces.reached.insert(symbol) {
            let known = self.traces.so_far.get(&symbol).cloned();
            return known.unwrap_or_else(|| Origin::either(Vec::new()));
        }
        let origin = trace(self);
        if self.traces.so_far.get(&symbol) != Some(&origin) {
            self.traces.changed = true;
            self.traces.so_far.insert(symbol, origin.clone());
        }
        origin
    }
}
