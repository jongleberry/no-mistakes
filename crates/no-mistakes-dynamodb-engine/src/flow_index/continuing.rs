use super::{Binding, FlowIndex, Loop, Request};
use rustc_hash::FxHashMap;

impl Loop {
    pub fn reaches(&self, id: &Request, expected: Binding) -> bool {
        let mut edges = self
            .carried
            .iter()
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
    pub fn with_cleanup(&mut self, span: oxc_span::Span, walk: impl FnOnce(&mut Self)) {
        self.cleanup.push(span.start as usize..span.end as usize);
        walk(self);
        self.cleanup.pop();
    }

    pub fn enter_loop(&mut self, key: usize) -> Option<usize> {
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
                reaching.remove(request);
            }
            reaching.extend(scope.copies.clone());
            for frame in self.pending.iter().filter(|f| f.destination == at) {
                reaching.extend(frame.copies.clone());
            }
        }
        // Later statements on the fallthrough path cannot change this edge.
        let scope = self.loops.entry(key).or_default();
        scope.first_continue.get_or_insert(position);
        scope.carried.push((position, reaching));
    }
}
