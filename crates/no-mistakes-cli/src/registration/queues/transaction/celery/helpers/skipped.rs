//! Once replay is bounded, retain the old origins but lose proof that a
//! captured binding (or the input of a lazy iterator) is still unchanged.
use super::{frames, BTreeSet, Binding, ClosureCall, Effects, Scope};
use no_mistakes_dynamodb_engine::python::scope_flow::ScopeBinding;

#[derive(Default)]
pub(super) struct Writes {
    reads: BTreeSet<String>,
    copies: BTreeSet<String>,
    assigned: BTreeSet<String>,
    mutated: BTreeSet<String>,
}

mod body;
mod inputs;

impl Effects {
    // Follow known sibling calls without replaying bodies. A diamond or
    // cycle in the skipped graph must not recreate the expansion problem.
    fn changed_names(&mut self, id: u32, scope: &Scope) -> inputs::Changes {
        let mut changed = inputs::Changes::default();
        let mut pending = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some((_, node)) = self.nested.get(&id) else {
                continue;
            };
            let writes = self.skipped.entry(id).or_insert_with(|| Writes::scan(node));
            changed.mutated.extend(writes.mutated.iter().cloned());
            // Only a standalone builtin list(name) on a known repeatable
            // value proves that no shared cursor advances. Resolve the
            // builtin here, outside the scope-independent cached scan.
            for name in &writes.copies {
                if scope.contains_key("list")
                    || !matches!(scope.get(name), Some(Binding::Reiterable))
                {
                    changed.mutated.insert(name.clone());
                }
            }
            for name in writes.reads.union(&writes.copies) {
                // A referenced sibling can be handed to another consumer.
                if let Some(Binding::Helper(helper)) = scope.get(name) {
                    if helper.nested {
                        pending.push(helper.id);
                    }
                }
            }
            for name in &writes.reads {
                // Separate calls to the builtin range create independent
                // iterators even when both bodies mention the same name.
                if name != "range" || scope.contains_key(name) {
                    changed.reads.insert(name.clone());
                }
                if matches!(scope.get(name), Some(Binding::Deferred(_)))
                    || matches!(scope.get(name), Some(Binding::Uncertain(u)) if !u.deferred.is_empty())
                {
                    changed.mutated.insert(name.clone());
                }
            }
            changed.rebound.extend(writes.assigned.iter().cloned());
        }
        changed.capture_inputs(scope);
        changed.names.extend(changed.rebound.iter().cloned());
        changed.names.extend(changed.mutated.iter().cloned());
        changed
    }

    pub(super) fn skip(
        &mut self,
        id: u32,
        scope: &Scope,
        caller: &mut Scope,
        pending: &mut [ClosureCall],
        eager: &[u32],
    ) {
        let changed = self.changed_names(id, scope);
        if changed.names.is_empty() && changed.reads.is_empty() {
            return;
        }
        for (name, binding) in scope {
            if !changed.names.contains(name) && !changed.affects_generator(binding) {
                continue;
            }
            let mut uncertain = binding.to_uncertain();
            if let Binding::Uncertain(value) = &mut uncertain {
                value.changed_by_skip = true;
                value.task |= changed.rebound.contains(name);
            }
            frames::propagate(name, &uncertain, true, caller, pending, eager, false);
        }
    }
}

pub(in super::super) fn changed_item(binding: Binding) -> Option<Binding> {
    match binding {
        Binding::Uncertain(mut u) if u.changed_by_skip => {
            u.task = true;
            Some(Binding::Uncertain(u))
        }
        _ => None,
    }
}
