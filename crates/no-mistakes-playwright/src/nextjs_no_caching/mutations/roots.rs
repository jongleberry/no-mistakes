use oxc_semantic::{Scoping, SymbolId};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(super) struct RefEdges {
    aliases: FxHashMap<SymbolId, Vec<SymbolId>>,
    spread_copies: FxHashMap<SymbolId, Vec<SymbolId>>,
    nested_owners: FxHashMap<SymbolId, Vec<SymbolId>>,
    nested_targets: FxHashMap<SymbolId, Vec<SymbolId>>,
}

impl RefEdges {
    fn add(map: &mut FxHashMap<SymbolId, Vec<SymbolId>>, from: SymbolId, to: SymbolId) {
        if from != to {
            map.entry(from).or_default().push(to);
        }
    }

    pub(super) fn add_alias(&mut self, left: SymbolId, right: SymbolId) {
        Self::add(&mut self.aliases, left, right);
        Self::add(&mut self.aliases, right, left);
    }

    pub(super) fn add_spread_copy(&mut self, lhs: SymbolId, rhs: SymbolId) {
        Self::add(&mut self.spread_copies, lhs, rhs);
        Self::add(&mut self.spread_copies, rhs, lhs);
    }

    pub(super) fn add_nested_ref(&mut self, owner: SymbolId, target: SymbolId) {
        Self::add(&mut self.nested_owners, target, owner);
        Self::add(&mut self.nested_targets, owner, target);
    }

    pub(super) fn propagate(
        &self,
        scoping: &Scoping,
        mut shallow: FxHashSet<SymbolId>,
        mut deep: FxHashSet<SymbolId>,
    ) -> FxHashSet<u32> {
        shallow.extend(deep.iter().copied());
        let mut deep_queue: Vec<SymbolId> = deep.iter().copied().collect();
        let mut shallow_queue: Vec<SymbolId> = shallow.iter().copied().collect();
        while !deep_queue.is_empty() || !shallow_queue.is_empty() {
            while let Some(sym) = deep_queue.pop() {
                for &next in self
                    .aliases
                    .get(&sym)
                    .into_iter()
                    .flatten()
                    .chain(self.spread_copies.get(&sym).into_iter().flatten())
                    .chain(self.nested_targets.get(&sym).into_iter().flatten())
                {
                    if deep.insert(next) {
                        deep_queue.push(next);
                        if shallow.insert(next) {
                            shallow_queue.push(next);
                        }
                    }
                }
            }
            while let Some(sym) = shallow_queue.pop() {
                for &next in self.aliases.get(&sym).into_iter().flatten() {
                    if shallow.insert(next) {
                        shallow_queue.push(next);
                    }
                }
                for &owner in self.nested_owners.get(&sym).into_iter().flatten() {
                    if deep.insert(owner) {
                        deep_queue.push(owner);
                    }
                    if shallow.insert(owner) {
                        shallow_queue.push(owner);
                    }
                }
            }
        }
        shallow
            .into_iter()
            .map(|sym| scoping.symbol_span(sym).start)
            .collect()
    }
}
