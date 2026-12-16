use super::{Binding, ExitFrame, FlowIndex, Loop, Request};
use rustc_hash::FxHashMap;

impl Loop {
    // A skipped send that rewrites the request cannot preserve a subset from
    // a previous iteration. Check for a subset on a different continuing edge.
    pub fn mixed_subset(&self, id: &Request, call: usize) -> bool {
        let subset = Some(&Binding::Subset(call));
        (!self.terminal && self.copies.get(id) == subset)
            || self.carried.iter().any(|(_, edge)| edge.get(id) == subset)
    }

    pub fn reaches(&self, id: &Request, expected: Binding) -> bool {
        let mut edges = self
            .carried
            .iter()
            .filter(|(at, edge)| {
                !matches!(expected, Binding::Subset(call) if *at < call && !edge.contains_key(id))
            })
            .map(|(_, edge)| edge)
            .chain((!self.terminal).then_some(&self.copies))
            .peekable();
        // Any advancing edge can paginate. Every retry must use the subset.
        if matches!(expected, Binding::Subset(_)) {
            edges.peek().is_some() && edges.all(|edge| edge.get(id) == Some(&expected))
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
        let mut current = self.current;
        while let Some(at) = current {
            for frame in self.pending.iter().rev().filter(|f| f.destination == at) {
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
        for (id, value) in reaching {
            // One advancing path can paginate. A conditional batch write
            // invalidates the subset proof even if another path preserves it.
            let prior = scope.break_writes.entry(id).or_insert(value);
            if matches!(value, Binding::Token(_)) {
                *prior = value;
            }
        }
    }

    // A nonempty finite child can update a request used by its parent.
    // Preserve declaration identity after the child scope has been popped.
    pub fn complete_child(&mut self, guaranteed: Option<&str>) {
        let Some(key) = self.current else { return };
        let child = &self.loops[&key];
        let Some(parent) = child.parent else { return };
        let falls_through = !child.terminal && child.first_continue.is_none();
        let effects: Vec<_> = child
            .break_writes
            .keys()
            .chain(
                child
                    .writes
                    .keys()
                    .filter(|id| falls_through && !child.break_writes.contains_key(*id)),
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
        for (name, value) in effects {
            // An optional subset assignment leaves a path sending the original.
            // Unlike a cursor advance, a subset must hold on every path.
            if let Some(Binding::Subset(call)) = value {
                if guaranteed != Some(name.as_str()) || !self.loops[&key].single_write(&name) {
                    let request = self.request(&name);
                    self.write(&name);
                    self.loops
                        .entry(parent)
                        .or_default()
                        .overwritten
                        .insert((call, request));
                    continue;
                }
            }
            self.write(&name);
            if let Some(binding) = value {
                self.copy_field(&name, binding);
            }
        }
        self.current = Some(key);
    }

    pub fn with_cleanup(&mut self, span: oxc_span::Span, walk: impl FnOnce(&mut Self)) {
        self.cleanup.push(span.start as usize..span.end as usize);
        walk(self);
        self.cleanup.pop();
    }

    pub fn enter_loop(&mut self, key: usize) -> Option<usize> {
        if let Some(paths) = self.batch_paths() {
            paths.unsupported = true;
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
        for at in path.into_iter().rev() {
            let scope = &self.loops[&at];
            for request in scope.writes.keys() {
                reaching.insert(request.clone(), Binding::Written);
            }
            reaching.extend(scope.copies.clone());
            for frame in self.pending.iter().filter(|f| f.destination == at) {
                reaching.extend(frame.copies.clone());
            }
        }
        // Later statements on the fallthrough path cannot change this edge.
        let scope = self.loops.entry(key).or_default();
        // Only a continue bypassing the exit can resend a replaced subset.
        for frame in self.pending.iter().filter(|f| f.destination == key) {
            for request in frame.copies.keys() {
                *scope.writes.entry(request.clone()).or_default() += 1;
            }
            scope.overwritten.extend(frame.overwritten.iter().cloned());
        }
        scope.first_continue.get_or_insert(position);
        scope.carried.push((position, reaching));
    }
}
