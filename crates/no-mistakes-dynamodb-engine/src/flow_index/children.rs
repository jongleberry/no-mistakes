use super::{Binding, FlowIndex};

impl FlowIndex {
    pub fn conditional(&mut self, visit: impl FnOnce(&mut Self)) {
        if let Some(scope) = self.active() {
            scope.conditional += 1;
        }
        self.conditional_depth += 1;
        visit(self);
        self.conditional_depth -= 1;
        if let Some(scope) = self.active() {
            scope.conditional -= 1;
        }
    }

    // Even a possibly empty child can invalidate a request used by its parent.
    // Preserve declaration identity after the child scope has been popped.
    pub fn complete_child(&mut self, nonempty: bool, guaranteed: Option<&str>) {
        let Some(key) = self.current else { return };
        let child = &self.loops[&key];
        let Some(parent) = child.parent else { return };
        let untracked = self.child_untracked(child);
        let falls_through = !child.terminal && child.first_continue.is_none();
        let effects: Vec<_> = child
            .break_writes
            .keys()
            .chain(
                child
                    .writes
                    .keys()
                    .filter(|id| !child.break_writes.contains_key(*id)),
            )
            .filter(|id| self.request(&id.0) == **id)
            .map(|id| {
                let normal = child.copies.get(id).copied().filter(|_| falls_through);
                let value = match child.break_writes.get(id) {
                    Some(token @ Binding::Token(_)) => Some(*token),
                    Some(_) => normal.filter(|v| matches!(v, Binding::Token(_))),
                    None => normal,
                };
                (id.0.clone(), value)
            })
            .collect();
        self.current = Some(parent);
        if let Some(scope) = self.active() {
            scope.untracked_writes.extend(untracked);
        }
        for (name, value) in effects {
            let proven = value.filter(|binding| {
                nonempty
                    && match binding {
                        Binding::Subset(..) => {
                            guaranteed == Some(name.as_str())
                                && self.loops[&key].single_write(&name)
                        }
                        Binding::Token(_) => true,
                        _ => false,
                    }
            });
            let request = self.request(&name);
            self.write(&name);
            if let Some(binding) = proven {
                self.copy_field(&name, binding);
            } else {
                self.loops
                    .entry(parent)
                    .or_default()
                    .child_writes
                    .entry(request)
                    .or_insert(key);
            }
        }
        self.current = Some(key);
    }
}
