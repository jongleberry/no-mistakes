use super::{Binding, FlowIndex, Request};

impl FlowIndex {
    pub(crate) fn declare_function_var(&mut self, name: &str, position: usize) {
        self.declarations[self.function_base]
            .entry(name.to_owned())
            .or_insert(position);
        self.scopes[self.function_base]
            .entry(name.to_owned())
            .or_default();
    }

    pub(crate) fn write_function_var(&mut self, name: &str, position: usize) {
        self.declare_function_var(name, position);
        self.write(name);
        // A block-local overlay can preserve the exact initializer during
        // that block. Its write still invalidates any previous outer value.
        self.scopes[self.function_base].insert(name.to_owned(), None);
    }

    pub(crate) fn enclosing_binding_scope(&self, name: &str) -> Option<usize> {
        let last = self.scopes.len().checked_sub(1)?;
        let scope = self
            .declarations
            .iter()
            .rposition(|scope| scope.contains_key(name))?;
        (scope >= self.function_base && scope < last).then_some(scope)
    }

    pub(super) fn record_copy_to(&mut self, request: Request, value: Binding) {
        if let Some(frame) = self
            .pending
            .last_mut()
            .filter(|f| Some(f.destination) == self.current)
        {
            frame.copies.insert(request, value);
        } else if let Some(scope) = self.active() {
            if scope.conditional == 0
                && matches!(value, Binding::Subset(call, _) if scope.child_writes.get(&request).is_some_and(|at| *at > call))
            {
                scope.child_writes.remove(&request);
            }
            scope.copies.insert(request, value);
        }
    }

    pub fn bind_declared_response(
        &mut self,
        id: &str,
        value: Option<Binding>,
        alias: Option<&Request>,
    ) {
        let request = self.request(id);
        if let Some(paths) = self.batch_paths() {
            paths.write(&request, value, alias);
        }
        self.bind_value(id.to_owned(), value);
    }

    pub fn copy_field(&mut self, target: &str, value: Binding) {
        self.record_copy_to(self.request(target), value);
    }

    fn invalidate_truthy_guard(&mut self, mut key: usize, request: &Request) {
        while let Some(scope) = self.loops.get_mut(&key) {
            if scope.batch_paths.truthy_at_entry.as_ref() == Some(request) {
                scope.batch_paths.truthy_at_entry = None;
            }
            let Some(parent) = scope.parent else { break };
            key = parent;
        }
    }

    fn record_write(&mut self, request: Request, cursor_copy: bool) {
        // Only a proven copy of the same key preserves a continuation token.
        let preserves =
            |value: Option<&Binding>| cursor_copy && matches!(value, Some(Binding::Token(_)));
        if let Some(key) = self.current {
            self.invalidate_truthy_guard(key, &request);
            let scope = self.loops.entry(key).or_default();
            for (position, edge) in &mut scope.carried {
                if !preserves(edge.get(&request))
                    && self.cleanup.iter().any(|(span, depth)| {
                        span.contains(position) && self.pending.len() == *depth
                    })
                {
                    if let Some(Binding::Subset(call, _)) =
                        edge.insert(request.clone(), Binding::Written)
                    {
                        scope.overwritten.insert((call, request.clone()));
                    }
                }
            }
            // An early continue sees this write, but fallthrough past the
            // exiting branch still carries the incoming subset.
            if let Some(frame) = self.pending.last_mut().filter(|f| f.destination == key) {
                if preserves(frame.copies.get(&request)) {
                    return;
                }
                if let Some(Binding::Subset(call, _)) =
                    frame.copies.insert(request.clone(), Binding::Written)
                {
                    frame.overwritten.insert((call, request));
                }
                return;
            }
            if preserves(scope.copies.get(&request)) {
                return;
            }
            *scope.writes.entry(request.clone()).or_default() += 1;
            if let Some(Binding::Subset(call, _)) = scope.copies.remove(&request) {
                scope.overwritten.insert((call, request));
            }
        }
    }

    pub fn record_member_write(&mut self, target: &str, cursor_copy: bool) {
        let request = self.request(target);
        if let Some(paths) = self.batch_paths() {
            for path in &mut paths.live {
                path.write_member(&request);
            }
        }
        self.record_write(request, cursor_copy);
    }

    pub fn record_subset_read(&mut self, target: &str, source: &str, call: usize, field: u8) {
        let request = self.request(target);
        let receiver = self.request(source);
        if let Some(paths) = self.batch_paths() {
            paths.write_subset(&request, &receiver, call, field);
        }
        self.record_write(request.clone(), false);
        self.record_copy_to(request, Binding::Subset(call, field));
    }

    pub fn record_assignment(&mut self, target: &str, value: Option<Binding>, alias: Option<&str>) {
        let request = self.request(target);
        let alias = alias.map(|name| self.request(name));
        if let Some(scope) = self.active() {
            scope.batch_paths.write(&request, value, alias.as_ref());
        }
        self.record_write(request.clone(), false);
        if let Some(value) = value {
            self.record_copy_to(request, value);
        }
    }
}
