use super::{Action, Binding, ClosureCall, Effects, Scope};

use no_mistakes_dynamodb_engine::python::scope_flow::ScopeBinding;
impl Effects {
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
    ) {
        let Some(frame) = self.frames.remove(&outer) else {
            return;
        };
        for (name, binding) in frame {
            if before.get(&name) == Some(&binding) {
                continue;
            }
            let mut overwritten = false;
            for call in pending.iter_mut() {
                if let Action::Rebind(target) = &call.action {
                    if target == &name {
                        overwritten = true;
                        break;
                    }
                    continue;
                }
                call.scope.insert(name.clone(), binding.clone());
            }
            if !overwritten {
                caller.insert(name, binding);
            }
        }
    }
}
