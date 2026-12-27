//! Once replay is bounded, retain the old origins but lose proof that a
//! captured binding (or the input of a lazy iterator) is still unchanged.
use super::{frames, BTreeSet, Binding, ClosureCall, Effects, Scope};
use no_mistakes_dynamodb_engine::python::scope_flow::{bind_params, ScopeBinding};

use ruff_python_ast::{visitor::Visitor, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Writes {
    reads: BTreeSet<String>,
    calls: BTreeSet<String>,
    consumed: BTreeSet<String>,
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
            for name in &writes.reads {
                if !matches!(scope.get(name), Some(Binding::Reiterable)) {
                    changed.reads.insert(name.clone());
                }
                if matches!(scope.get(name), Some(Binding::Deferred(_)))
                    || matches!(scope.get(name), Some(Binding::Uncertain(u)) if !u.deferred.is_empty())
                {
                    changed.mutated.insert(name.clone());
                }
            }
            changed.rebound.extend(writes.assigned.iter().cloned());
            for name in &writes.calls {
                if let Some(Binding::Helper(helper)) = scope.get(name) {
                    if helper.nested && (!helper.generator || writes.consumed.contains(name)) {
                        pending.push(helper.id);
                    }
                }
            }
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

struct Frame<'a> {
    body: body::Body<'a>,
    parent: Option<Rc<Self>>,
}

impl Frame<'_> {
    fn owner(self: &Rc<Self>, name: &str) -> Option<Rc<Self>> {
        let mut current = Some(self);
        while let Some(frame) = current {
            if !frame.body.shared.contains(name) && frame.body.assigned.contains(name) {
                return Some(Rc::clone(frame));
            }
            current = frame.parent.as_ref();
        }
        None
    }
}

impl Writes {
    // Inner definitions have no runtime helper IDs because their enclosing
    // body was skipped. Resolve direct calls in their lexical environment,
    // visiting each definition at most once even across recursive calls.
    fn scan(root: &StmtFunctionDef) -> Self {
        let mut result = Self::default();
        let mut pending = vec![(root, None)];
        let mut seen = BTreeSet::new();
        while let Some((node, parent)) = pending.pop() {
            if !seen.insert(node.start()) {
                continue;
            }
            let mut body = body::Body::default();
            let mut params = std::collections::BTreeMap::new();
            bind_params(&node.parameters, &mut params, ());
            body.assigned.extend(params.into_keys());
            for stmt in &node.body {
                body.visit_stmt(stmt);
            }
            body.follow_aliases();
            let frame = Rc::new(Frame { body, parent });
            let body = &frame.body;
            for name in body.shared.intersection(&body.assigned) {
                if frame.owner(name).is_none() {
                    result.assigned.insert(name.clone());
                }
            }
            for name in &body.reads {
                if frame.owner(name).is_none() {
                    result.reads.insert(name.clone());
                }
            }
            for name in &body.mutated {
                if frame.owner(name).is_none() {
                    result.mutated.insert(name.clone());
                }
            }
            for name in &body.calls {
                let Some(owner) = frame.owner(name) else {
                    result.calls.insert(name.clone());
                    if body.consumed.contains(name) {
                        result.consumed.insert(name.clone());
                    }
                    continue;
                };
                if let Some(&child) = owner.body.defs.get(name) {
                    if !child.is_async
                        && (body.consumed.contains(name)
                            || !super::super::generators::yields(&child.body))
                    {
                        pending.push((child, Some(owner)));
                    }
                }
            }
        }
        result
    }
}
