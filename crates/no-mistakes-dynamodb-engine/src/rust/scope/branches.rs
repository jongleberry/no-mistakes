use super::super::scope_merge::merge_local_builder;
use super::{LocalBuilderEntry, RustCollector};
use rustc_hash::FxHashMap;

pub(in crate::rust) type Bindings = FxHashMap<String, Option<LocalBuilderEntry>>;

#[derive(Default)]
pub(in crate::rust) struct BuilderScope {
    pub(super) exits: Option<super::exits::LoopExits>,
    pub(super) stopped: bool,
    pub(super) returns: Option<Vec<(bool, Bindings)>>,
    pub(super) futures: FxHashMap<String, super::futures::Effects>,
    pub(super) locals: Bindings,
    // Keep writes to outer bindings even if a later let shadows the name.
    pub(super) writes: Bindings,
}

impl RustCollector<'_> {
    pub(in crate::rust) fn lookup_local_builder(&self, name: &str) -> Option<LocalBuilderEntry> {
        self.local_builder_scopes
            .iter()
            .rev()
            .find_map(|scope| scope.locals.get(name).or_else(|| scope.writes.get(name)))
            .cloned()
            .flatten()
    }

    pub(in crate::rust) fn bind_local_builder(
        &mut self,
        name: String,
        entry: Option<LocalBuilderEntry>,
    ) {
        let scope = self.local_builder_scopes.last_mut().expect("builder scope");
        scope.futures.remove(&name);
        scope.locals.insert(name, entry);
    }

    pub(in crate::rust) fn assign_local_builder(
        &mut self,
        name: &str,
        entry: Option<LocalBuilderEntry>,
    ) {
        let scope = self.local_builder_scopes.last_mut().expect("builder scope");
        if let Some(local) = scope.locals.get_mut(name) {
            *local = entry;
        } else {
            scope.writes.insert(name.to_owned(), entry);
        }
    }

    pub(in crate::rust) fn take_branch(&mut self) -> Bindings {
        self.pop_other_scopes();
        self.local_builder_scopes
            .pop()
            .expect("builder scope")
            .writes
    }

    pub(in crate::rust) fn finish_block(&mut self) {
        let stopped = self.stopped();
        let writes = self.take_branch();
        if stopped {
            self.stop_path();
        } else {
            self.apply_writes(writes);
        }
    }

    pub(super) fn apply_writes(&mut self, writes: Bindings) {
        for (name, entry) in writes {
            self.assign_local_builder(&name, entry);
        }
    }

    pub(in crate::rust) fn pop_block_scopes(&mut self) {
        let branch = self.take_branch();
        self.join_builder_branches(branch, Bindings::default());
    }

    // Only a path without a write can carry the incoming builder to the join.
    pub(in crate::rust) fn join_builder_branches(&mut self, left: Bindings, mut right: Bindings) {
        for (name, a) in left {
            let b = right
                .remove(&name)
                .unwrap_or_else(|| self.lookup_local_builder(&name));
            let merged = merge_local_builder(b.as_ref(), a.as_ref());
            self.assign_local_builder(&name, merged);
        }
        for (name, b) in right {
            let a = self.lookup_local_builder(&name);
            let merged = merge_local_builder(a.as_ref(), b.as_ref());
            self.assign_local_builder(&name, merged);
        }
    }
}

impl RustCollector<'_> {
    pub(in crate::rust) fn take_arm(&mut self) -> Option<Bindings> {
        let stopped = self.stopped();
        let writes = self.take_branch();
        (!stopped).then_some(writes)
    }

    pub(in crate::rust) fn finish_if(&mut self, left: Option<Bindings>, right: Option<Bindings>) {
        match (left, right) {
            (Some(a), Some(b)) => self.join_builder_branches(a, b),
            (Some(a), None) | (None, Some(a)) => self.apply_writes(a),
            (None, None) => self.stop_path(),
        }
    }
}
