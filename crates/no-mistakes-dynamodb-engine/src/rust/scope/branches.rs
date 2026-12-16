use super::super::scope_merge::merge_local_builder;
use super::{LocalBuilderEntry, RustCollector};
use rustc_hash::FxHashMap;

// Resolve names when the write is captured. Replaying the resulting key
// must not look up a shadowing declaration at the await site.
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(in crate::rust) struct Key(usize, usize);

#[derive(Clone, Default)]
pub(in crate::rust) struct Value {
    pub(super) builder: Option<LocalBuilderEntry>,
    pub(super) future: Option<super::futures::Effects>,
}

pub(in crate::rust) type Bindings = FxHashMap<Key, Value>;

#[derive(Default)]
pub(in crate::rust) struct BuilderScope {
    pub(super) exits: Option<super::exits::LoopExits>,
    pub(super) stopped: bool,
    pub(super) returns: Option<Vec<(bool, Bindings)>>,
    names: FxHashMap<String, Key>,
    pub(super) locals: Bindings,
    // Keep writes to outer bindings even if a later let shadows the name.
    pub(super) writes: Bindings,
}

impl RustCollector<'_> {
    pub(super) fn builder_key(&self, name: &str) -> Option<Key> {
        self.local_builder_scopes
            .iter()
            .rev()
            .find_map(|s| s.names.get(name).copied())
    }

    pub(super) fn value_at(&self, key: Key) -> Value {
        self.local_builder_scopes
            .iter()
            .rev()
            .find_map(|scope| scope.locals.get(&key).or_else(|| scope.writes.get(&key)))
            .cloned()
            .unwrap_or_default()
    }

    pub(in crate::rust) fn lookup_local_builder(&self, name: &str) -> Option<LocalBuilderEntry> {
        self.value_at(self.builder_key(name)?).builder
    }

    pub(in crate::rust) fn bind_local_builder(
        &mut self,
        name: String,
        builder: Option<LocalBuilderEntry>,
    ) {
        let depth = self.local_builder_scopes.len();
        let scope = self.local_builder_scopes.last_mut().expect("builder scope");
        let key = Key(depth, scope.locals.len());
        scope.names.insert(name, key);
        scope.locals.insert(
            key,
            Value {
                builder,
                future: None,
            },
        );
    }

    pub(in crate::rust) fn assign_local_builder(
        &mut self,
        name: &str,
        builder: Option<LocalBuilderEntry>,
    ) {
        if let Some(key) = self.builder_key(name) {
            self.write_value(
                key,
                Value {
                    builder,
                    future: None,
                },
            );
        }
    }

    pub(super) fn write_value(&mut self, key: Key, value: Value) {
        let scope = self.local_builder_scopes.last_mut().expect("builder scope");
        if let Some(local) = scope.locals.get_mut(&key) {
            *local = value;
        } else {
            scope.writes.insert(key, value);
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
            self.write_value(name, entry);
        }
    }

    pub(in crate::rust) fn pop_block_scopes(&mut self) {
        let branch = self.take_branch();
        self.join_builder_branches(branch, Bindings::default());
    }

    // Only a path without a write can carry the incoming builder to the join.
    pub(in crate::rust) fn join_builder_branches(&mut self, left: Bindings, mut right: Bindings) {
        for (key, a) in left {
            let b = right.remove(&key).unwrap_or_else(|| self.value_at(key));
            self.join_values(key, b, a);
        }
        for (key, b) in right {
            self.join_values(key, self.value_at(key), b);
        }
    }

    fn join_values(&mut self, key: Key, a: Value, b: Value) {
        let builder = merge_local_builder(a.builder.as_ref(), b.builder.as_ref());
        let future = self.join_futures(a.future, b.future);
        self.write_value(key, Value { builder, future });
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
