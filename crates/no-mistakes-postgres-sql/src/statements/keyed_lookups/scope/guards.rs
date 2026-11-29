use super::{LookupHistory, ScopeStack};

impl ScopeStack {
    pub(in crate::statements::keyed_lookups) fn outer_guards(&self) -> LookupHistory {
        self.outer_guards.correlated_guards()
    }

    pub(in crate::statements::keyed_lookups) fn with_outer_guards(
        &mut self,
        guards: LookupHistory,
        inspect: impl FnOnce(&mut Self),
    ) {
        let old = std::mem::replace(&mut self.outer_guards, guards);
        inspect(self);
        self.outer_guards = old;
    }
}
