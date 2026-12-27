use super::{Action, Binding, ClosureCall, Effects, Scope};

use no_mistakes_dynamodb_engine::python::scope_flow::{merge_into, ScopeBinding};

impl Effects {
    pub(in super::super) fn record_cleanup(&mut self) {
        if let Some(id) = self.current.filter(|id| self.active.contains(id)) {
            self.cleanup.insert(id);
        }
    }

    // A return leaves the local flow but is still a normal exit for the
    // caller. Merge those paths with any fallthrough before writing cells.
    pub(in super::super) fn record_return(&mut self, scope: &Scope) {
        if let Some(id) = self.current.filter(|id| self.active.contains(id)) {
            merge_into(self.returns.entry(id).or_default(), scope);
        }
    }
    pub(super) fn merge_returns(&mut self, id: u32, scope: &mut Scope, falls_through: bool) {
        let cleanup = self.cleanup.remove(&id);
        if let Some(mut exits) = self.returns.remove(&id) {
            if falls_through {
                merge_into(&mut exits, scope);
            }
            if let Some(mut merged) = exits {
                // A saved return precedes cleanup. Only a joined set of
                // possible receivers is safe when a finalizer can override it.
                if let Some(names) = self.nonlocals.get(&id).filter(|_| cleanup) {
                    for name in names {
                        let saved = merged.remove(name).unwrap_or(Binding::Local);
                        let final_value = scope.get(name).cloned().unwrap_or(Binding::Local);
                        let mut value = saved.combine_uncertain(final_value);
                        if let Binding::Uncertain(u) = &mut value {
                            u.task = true;
                            u.bound_task = true;
                            u.celery_app = true;
                            u.tx_boundary = true;
                        }
                        merged.insert(name.clone(), value);
                    }
                }
                *scope = merged;
            }
        }
    }

    pub(super) fn write_nonlocals(
        &mut self,
        id: u32,
        owner: Option<u32>,
        inner: &Scope,
        conditional: bool,
    ) {
        let Some(names) = self.nonlocals.remove(&id) else {
            return;
        };
        for name in names {
            let value = inner.get(&name).cloned().unwrap_or(Binding::Local);
            // A captured cell can pass through multiple enclosing functions.
            // Update each active view of it, ending at its declaring scope.
            let mut current = owner;
            loop {
                if let Some(frame) = self.frames.get_mut(&current) {
                    let old = frame.get(&name).cloned().unwrap_or(Binding::Local);
                    let next = if old != value && conditional {
                        old.combine_uncertain(value.clone())
                    } else {
                        value.clone()
                    };
                    frame.insert(name.clone(), next);
                }
                let Some((parent, node)) = current.and_then(|id| self.nested.get(&id)) else {
                    break;
                };
                if super::lexical::declares(node, &name) {
                    break;
                }
                current = *parent;
            }
        }
    }

    pub(super) fn restore_frame(
        &mut self,
        outer: Option<u32>,
        before: &Scope,
        caller: &mut Scope,
        pending: &mut [ClosureCall],
        eager: &[u32],
    ) {
        let Some(frame) = self.frames.remove(&outer) else {
            return;
        };
        for (name, binding) in frame {
            if before.get(&name) == Some(&binding) {
                continue;
            }
            propagate(
                &name,
                &binding,
                before.contains_key(&name),
                caller,
                pending,
                eager,
                false,
            );
        }
    }
}

pub(super) fn propagate(
    name: &str,
    binding: &Binding,
    declared: bool,
    caller: &mut Scope,
    pending: &mut [ClosureCall],
    eager: &[u32],
    mut conditional: bool,
) {
    let mut overwritten = false;

    for call in pending.iter_mut() {
        if let Action::Rebind { target, .. } = &call.action {
            update(&mut call.scope, name, binding, conditional);
            if target == name {
                if eager.contains(&call.offset) {
                    overwritten = true;
                    break;
                }
                conditional = true;
            }
            continue;
        }
        // An earlier helper may have replaced the queued callee
        // itself. Do not execute an obsolete helper summary.
        match &call.action {
            Action::Invoke {
                name: Some(target),
                line,
                ..
            }
            | Action::Unknown(target, line)
                if target == name =>
            {
                call.action = Action::Changed(*line);
            }
            _ => {}
        }
        // Comprehension targets have been hidden from the receiver's scope.
        // An enclosing cell write cannot change a comprehension local.
        if matches!(call.action, Action::Publish(..)) && !call.scope.contains_key(name) && declared
        {
            continue;
        }
        update(&mut call.scope, name, binding, conditional);
    }
    if !overwritten {
        update(caller, name, binding, conditional);
    }
}

fn update(scope: &mut Scope, name: &str, binding: &Binding, conditional: bool) {
    let value = if conditional {
        let old = scope.get(name).cloned().unwrap_or(Binding::Local);
        if &old == binding {
            return;
        }
        old.combine_uncertain(binding.clone())
    } else {
        binding.clone()
    };
    scope.insert(name.to_owned(), value);
}
