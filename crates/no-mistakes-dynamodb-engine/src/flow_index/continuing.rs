use super::{Binding, FlowIndex, Loop, Request};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(super) struct ExitFrame {
    pub(super) overwritten: FxHashSet<(usize, Request)>,
    pub(super) destination: usize,
    pub(super) copies: FxHashMap<Request, Binding>,
    pub(super) untracked: FxHashSet<Request>,
}

impl Loop {
    // A skipped send that rewrites the request cannot preserve a subset from
    // a previous iteration. Check for a subset on a different continuing edge.
    pub fn mixed_subset(&self, id: &Request, call: usize) -> bool {
        let carries_subset = |value: Option<&Binding>| matches!(value, Some(Binding::Subset(source, _)) if call == *source);
        (!self.terminal && carries_subset(self.copies.get(id)))
            || self
                .carried
                .iter()
                .any(|(_, edge)| carries_subset(edge.get(id)))
    }

    fn skipped(&self, at: usize, call: usize) -> bool {
        at < call
            || self.alternatives.iter().any(|(send, skip)| {
                (send.start as usize..send.end as usize).contains(&call)
                    && (skip.start as usize..skip.end as usize).contains(&at)
            })
    }

    pub fn reaches(&self, id: &Request, expected: Binding) -> bool {
        let mut edges = self
            .carried
            .iter()
            .filter(|(at, edge)| {
                !matches!(expected, Binding::Subset(call, _) if self.skipped(*at, call) && !edge.contains_key(id))
            })
            .map(|(_, edge)| edge)
            .chain((!self.terminal).then_some(&self.copies))
            .peekable();
        // Any advancing edge can paginate. Every retry must use the subset.
        if let Binding::Subset(call, _) = expected {
            edges.peek().is_some()
                && edges.all(|edge| matches!(edge.get(id), Some(Binding::Subset(source, _)) if *source == call))
        } else {
            edges.any(|edge| edge.get(id) == Some(&expected))
        }
    }
}

impl FlowIndex {
    // A block ending in return/break cannot carry a copy unless an earlier
    // continue bypasses that exit. Keep nested loops' pending copies separate.
    pub fn with_exit(&mut self, exits: bool, walk: impl FnOnce(&mut Self)) {
        if let Some(destination) = self.current.filter(|_| exits) {
            self.pending.push(ExitFrame {
                destination,
                ..ExitFrame::default()
            });
            walk(self);
            self.pending.pop();
        } else {
            walk(self);
        }
    }

    // A break can resume the parent after a child loop. A return cannot.
    pub fn record_break(&mut self, target: Option<usize>) {
        let Some(key) = target else { return };
        let mut reaching = FxHashMap::default();
        let mut untracked = FxHashSet::default();
        let mut current = self.current;
        while let Some(at) = current {
            for frame in self.pending.iter().rev().filter(|f| f.destination == at) {
                untracked.extend(frame.untracked.iter().cloned());
                for (id, value) in &frame.copies {
                    reaching.entry(id.clone()).or_insert(*value);
                }
            }
            // The destination already merges ordinary writes on fallthrough.
            // Its sibling branches do not necessarily reach this break.
            if at == key {
                break;
            }
            // A write before the exit block shadows an enclosing pending copy.
            let scope = &self.loops[&at];
            for id in scope.writes.keys() {
                reaching
                    .entry(id.clone())
                    .or_insert_with(|| scope.copies.get(id).copied().unwrap_or(Binding::Written));
            }
            current = scope.parent;
        }
        let scope = self.loops.entry(key).or_default();
        scope.break_untracked.extend(untracked);
        for (id, value) in reaching {
            // One advancing path can paginate. A conditional batch write
            // invalidates the subset proof even if another path preserves it.
            let prior = scope.break_writes.entry(id).or_insert(value);
            if matches!(value, Binding::Token(_)) {
                *prior = value;
            }
        }
    }

    pub fn in_cleanup(&self) -> bool {
        !self.cleanup.is_empty()
    }

    pub fn with_cleanup(&mut self, span: oxc_span::Span, walk: impl FnOnce(&mut Self)) {
        // An exit frame opened inside cleanup supersedes the saved continue.
        // Frames already active at entry can still be bypassed by that continue.
        self.cleanup
            .push((span.start as usize..span.end as usize, self.pending.len()));
        walk(self);
        self.cleanup.pop();
    }

    pub fn enter_loop(&mut self, key: usize) -> Option<usize> {
        self.enter_child_loop(key, false)
    }

    pub fn enter_child_loop(&mut self, key: usize, summarized: bool) -> Option<usize> {
        if let Some(paths) = self.batch_paths() {
            paths.unsupported |= !summarized;
            paths.summarized_child |= summarized;
        }
        self.loops.entry(key).or_default().parent = self.current;
        self.current.replace(key)
    }

    pub fn carry_pending(&mut self, label: Option<&str>, position: usize) {
        let destination = match label {
            Some(id) => self
                .labels
                .iter()
                .rev()
                .find(|(name, _)| name == id)
                .map(|(_, key)| *key),
            None => self.current,
        };
        let Some(key) = destination else { return };

        // Replay outer to inner so a write in the row loop can replace or
        // invalidate a cursor inherited from the pages loop.
        let mut path = Vec::new();
        let mut current = self.current;
        while let Some(at) = current {
            path.push(at);
            if at == key {
                break;
            }
            current = self.loops[&at].parent;
        }
        let mut reaching = FxHashMap::default();
        let mut untracked = FxHashSet::default();
        for at in path.into_iter().rev() {
            let scope = &self.loops[&at];
            for request in scope.writes.keys() {
                reaching.insert(request.clone(), Binding::Written);
            }
            reaching.extend(scope.copies.clone());
            for frame in self.pending.iter().filter(|f| f.destination == at) {
                reaching.extend(frame.copies.clone());
                untracked.extend(frame.untracked.iter().cloned());
            }
        }
        // Later statements on the fallthrough path cannot change this edge.
        let scope = self.loops.entry(key).or_default();
        scope.untracked_writes.extend(untracked);
        // Only a continue bypassing the exit can resend a replaced subset.
        for frame in self.pending.iter().filter(|f| f.destination == key) {
            for request in frame.copies.keys() {
                *scope.writes.entry(request.clone()).or_default() += 1;
            }
            scope.overwritten.extend(frame.overwritten.iter().cloned());
        }
        // A continue can leave through the next test without reaching a later handoff.
        if !scope.unconditional_retry {
            scope.cursor_exits.push(self.mutations.clone());
        }
        scope.first_continue.get_or_insert(position);
        scope.carried.push((position, reaching));
    }
}
