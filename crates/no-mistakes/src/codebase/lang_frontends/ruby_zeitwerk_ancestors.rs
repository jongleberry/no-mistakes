use super::Ancestor;
use std::collections::{BTreeMap, BTreeSet};

type ParentMap = BTreeMap<String, Vec<(Ancestor, String)>>;

#[derive(Default)]
pub(super) struct Hierarchy {
    application: ParentMap,
    all: ParentMap,
}

impl Hierarchy {
    pub(super) fn record(
        &mut self,
        module: Option<&str>,
        owner: String,
        kind: Ancestor,
        base: String,
    ) {
        if !module.is_some_and(|path| path.starts_with("spec/") || path.starts_with("test/")) {
            self.application
                .entry(owner.clone())
                .or_default()
                .push((kind, base.clone()));
        }
        self.all.entry(owner).or_default().push((kind, base));
    }

    // A test can reopen an application class without changing the
    // ancestors available to reads in the application itself.
    pub(super) fn for_reader(&self, module: Option<&str>) -> &ParentMap {
        if module.is_some_and(|path| path.starts_with("app/")) {
            &self.application
        } else {
            &self.all
        }
    }

    pub(super) fn sort(&mut self) {
        // Keep the recorded order within each kind. Lookup reverses it.
        for bases in self.application.values_mut().chain(self.all.values_mut()) {
            bases.sort_by_key(|(kind, _)| *kind);
        }
    }
}

pub(super) fn inherited<'a>(
    scope: &'a [String],
    parents: &'a ParentMap,
) -> impl Iterator<Item = &'a String> {
    // Apply inclusions in source order, leaving a shared ancestor at the
    // position of its first inclusion. Search the resulting order backwards.
    let mut seen = BTreeSet::new();
    let mut order = Vec::new();
    let mut stack: Vec<_> = scope.last().map(|name| (name, false)).into_iter().collect();
    while let Some((base, emit)) = stack.pop() {
        if emit {
            order.push(base);
        } else if seen.insert(base) {
            if Some(base) != scope.last() {
                stack.push((base, true));
            }
            if let Some(bases) = parents.get(base) {
                stack.extend(bases.iter().rev().map(|(_, name)| (name, false)));
            }
        }
    }
    order.into_iter().rev()
}
