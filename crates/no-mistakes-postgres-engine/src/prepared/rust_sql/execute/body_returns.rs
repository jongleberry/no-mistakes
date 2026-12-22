use super::{join, scope::Handle};
use std::collections::BTreeMap;

// Returning paths skip the rest of this body but still reach its caller.
// Keep only bindings visible at entry, excluding arm and block locals.
pub(super) struct BodyReturns {
    pub(super) depth: usize,
    pub(super) scopes: Option<Vec<BTreeMap<String, Handle>>>,
}

impl BodyReturns {
    pub(super) fn record(&mut self, scopes: &[BTreeMap<String, Handle>]) {
        let outer = &scopes[..self.depth];
        self.scopes = Some(match &self.scopes {
            Some(previous) => join::stacks(previous, outer),
            None => outer.to_vec(),
        });
    }
}
