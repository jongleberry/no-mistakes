//! Await makes an initializer opaque to property projection. It is not a
//! store. Follow its inputs back to imports whose returns completion can
//! check, stopping at confirmed executors and any actual fragment evidence.
use super::{Binding, Key, Read};
use crate::embedded::helpers::LookupCall;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Expression;

#[derive(Default)]
pub(in crate::embedded::tags::fragments) struct Inputs {
    awaited: FxHashSet<Binding>,
    calls: FxHashMap<Binding, FxHashMap<Binding, Vec<LookupCall>>>,
    sources: FxHashMap<Binding, Vec<Binding>>,
    pub(in crate::embedded::tags::fragments) selections: FxHashSet<Binding>,
    blocked: FxHashSet<Binding>,
}

impl Inputs {
    pub(in crate::embedded::tags::fragments) fn awaited(&mut self, target: &Binding) {
        self.awaited.insert(target.root().clone());
    }

    pub(in crate::embedded::tags::fragments) fn call(
        &mut self,
        target: &Binding,
        callee: &Binding,
        callee_expr: &Expression<'_>,
    ) {
        let Some(read) = Read::of(callee_expr) else {
            return;
        };
        if read.called || read.path.len() > 1 {
            return;
        }
        let name = (
            read.root.name.to_string(),
            read.path.first().map(ToString::to_string),
        );
        self.calls
            .entry(target.root().clone())
            .or_default()
            .entry(callee.clone())
            .or_default()
            .push(name);
    }

    pub(super) fn index<T>(
        &mut self,
        edges: &FxHashMap<Binding, Vec<Binding>>,
        keys: &FxHashSet<Key>,
        writes: &FxHashMap<Key, T>,
    ) {
        if self.awaited.is_empty() {
            return;
        }
        self.blocked.extend(
            keys.iter()
                .chain(writes.keys())
                .map(|key| key.1.root().clone()),
        );
        for (from, targets) in edges {
            for target in targets {
                self.sources
                    .entry(target.clone())
                    .or_default()
                    .push(from.clone());
            }
        }
    }
}

impl crate::embedded::tags::SqlTagNames {
    pub(in crate::embedded) fn data_calls(
        &self,
        read: &super::Read<'_, '_>,
        results: &FxHashSet<u32>,
    ) -> Option<std::sync::Arc<[LookupCall]>> {
        let facts = &self.fragments;
        let inputs = &facts.inputs;
        let root = facts.key(read).1;
        if inputs.awaited.is_empty() || !facts.written_related.contains(root.root()) {
            return None;
        }
        let mut pending = vec![root.root()];
        let mut seen = FxHashSet::default();
        let mut calls = std::collections::BTreeSet::new();
        let mut awaited = false;
        while let Some(target) = pending.pop() {
            if !seen.insert(target) {
                continue;
            }
            if inputs.blocked.contains(target)
                || facts.non_plain_subtrees.subtree.contains_key(target)
            {
                return None;
            }
            if matches!(target,Binding::Literal(id) if results.contains(id)) {
                continue;
            }
            if inputs.awaited.contains(target) {
                awaited = true;
            } else if facts.opaque.contains(&(false, target.clone()))
                && !inputs.calls.contains_key(target)
                && !inputs.selections.contains(target)
            {
                return None;
            }
            for source in inputs.sources.get(target).into_iter().flatten() {
                if let Some(lookups) = inputs.calls.get(target).and_then(|names| names.get(source))
                {
                    calls.extend(lookups.iter().cloned());
                } else if facts.imported.contains(source) {
                    return None;
                } else {
                    pending.push(source);
                }
            }
        }
        (awaited && !calls.is_empty()).then(|| calls.into_iter().collect())
    }
}
