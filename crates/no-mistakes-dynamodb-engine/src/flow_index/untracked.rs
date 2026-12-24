use super::{FlowIndex, Loop, Request};
use rustc_hash::FxHashSet;

/// The innermost function: its first scope, and the outer names it writes.
#[derive(Default)]
pub(super) struct Callback {
    base: usize,
    captured: FxHashSet<Request>,
}

impl Loop {
    pub(crate) fn written_untracked(&self, name: &str) -> bool {
        self.untracked_writes.iter().any(|(id, _)| id == name)
    }
}

impl FlowIndex {
    /// Walks a callback. Its parameters and locals are its own names. A write to
    /// a captured name counts for the loop around the callback, but not when or
    /// how often it runs.
    pub fn in_callback(&mut self, walk: impl FnOnce(&mut Self)) {
        let current = self.current.take();
        let callback = Callback {
            base: self.declarations.len(),
            ..Callback::default()
        };
        let outer = std::mem::replace(&mut self.callback, callback);
        self.push();
        walk(self);
        self.pop();
        self.current = current;
        for request in std::mem::replace(&mut self.callback, outer).captured {
            self.record_untracked(request);
        }
    }

    pub(super) fn capture_write(&mut self, request: &Request) {
        let own = self.declarations[self.callback.base..]
            .iter()
            .any(|scope| scope.contains_key(&request.0));
        if !own {
            self.callback.captured.insert(request.clone());
        }
    }

    /// A write whose value is not followed: the loop has no proof of what the
    /// name holds afterwards.
    pub fn write_untracked(&mut self, name: &str) {
        self.record_untracked(self.request(name));
    }

    fn record_untracked(&mut self, request: Request) {
        self.capture_write(&request);
        if let Some(scope) = self.active() {
            scope.untracked_writes.insert(request);
        }
    }

    /// Passes the writes of a loop without a condition to the loop around it.
    /// Which of its passes ends it is not followed, so neither is what a batch
    /// request or a cursor holds afterwards.
    pub fn complete_unconditional_child(&mut self) {
        let Some(key) = self.current else { return };
        let child = &self.loops[&key];
        let Some(parent) = child.parent else { return };
        let mut written = self.child_untracked(child);
        let names = child.writes.keys().chain(child.break_writes.keys());
        written.extend(names.filter(|id| self.request(&id.0) == **id).cloned());
        let scope = self.loops.entry(parent).or_default();
        scope.untracked_writes.extend(written);
    }

    // Names of the child's own scope are gone when it completes.
    pub(super) fn child_untracked(&self, child: &Loop) -> Vec<Request> {
        child
            .untracked_writes
            .iter()
            .filter(|id| self.request(&id.0) == **id)
            .cloned()
            .collect()
    }
}
