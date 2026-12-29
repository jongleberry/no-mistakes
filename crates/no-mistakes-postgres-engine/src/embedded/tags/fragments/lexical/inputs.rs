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
    pub(in crate::embedded::tags::fragments) direct: FxHashMap<u32, u32>,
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
        let name = LookupCall {
            name: read.root.name.to_string(),
            member: read.path.first().map(ToString::to_string),
            field: None,
        };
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
    pub(in crate::embedded) fn returns_template(&self, at: u32) -> bool {
        self.fragments
            .offsets
            .get(&at)
            .is_some_and(|id| self.fragments.template_helpers.contains(id))
    }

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
        // Only carry a property to the exact call that supplied its receiver.
        // Other calls need whole-result proof only when the selected field
        // has not been proven independent of them.
        let selection = facts
            .projections((read.called, root.clone()), false)
            .and_then(|paths| {
                let [Binding::Property(owner, field)] = paths.as_slice() else {
                    return None;
                };
                let Binding::Literal(at) = owner.as_ref() else {
                    return None;
                };
                Some((Binding::Literal(*inputs.direct.get(at)?), field.clone()))
            });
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
                    for mut call in lookups.iter().cloned() {
                        if let Some((_, field)) =
                            selection.as_ref().filter(|(source, _)| source == target)
                        {
                            call.field = Some(field.clone());
                        }
                        calls.insert(call);
                    }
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
