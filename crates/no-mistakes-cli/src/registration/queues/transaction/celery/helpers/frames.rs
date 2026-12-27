use super::{Binding, ClosureCall, Effects, Scope};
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
        let Some(frame) = self.frames.get_mut(&owner) else {
            return;
        };
        for name in names {
            let value = inner.get(&name).cloned().unwrap_or(Binding::Local);
            let old = frame.get(&name).cloned().unwrap_or(Binding::Local);
            let next = if old != value && conditional {
                old.combine_uncertain(value)
            } else {
                value
            };
            frame.insert(name, next);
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
            for call in pending.iter_mut() {
                call.scope.insert(name.clone(), binding.clone());
            }
            caller.insert(name, binding);
        }
    }
}
