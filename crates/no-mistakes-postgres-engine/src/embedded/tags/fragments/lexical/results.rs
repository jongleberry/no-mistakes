//! A confirmed executor consumes SQL and returns data. Only a write
//! overlapping the selected path can invalidate that proof.
use super::calls::ReadOrder;
use super::setters::Invocation;
use super::{Binding, FragmentBindings, Read};
use crate::embedded::tags::SqlTagNames;
use oxc_span::Span;

impl FragmentBindings {
    pub(super) fn index_non_plain_subtrees(&mut self) {
        if self.awaited.is_empty() {
            return;
        }
        let mut pending = std::mem::take(&mut self.calls.assignments);
        for (key, writes) in &self.written {
            for (field, write) in writes {
                if !write.plain {
                    pending.push((
                        (key.0, key.1.clone().property(field)),
                        Invocation::default(),
                    ));
                }
            }
        }
        for key in &self.opaque {
            if !key.0 && !matches!(key.1, Binding::Literal(_)) && !self.parameters.contains(&key.1)
            {
                pending.push((key.clone(), Invocation::default()));
            }
        }
        self.non_plain_subtrees = self.project_writes(pending);
    }
}

// Source order is meaningful only inside one function. With effects in two
// functions at least one is unordered relative to any particular read.
#[derive(Clone, Copy)]
struct Effects {
    function: Option<Span>,
    first: u32,
}

impl Effects {
    fn include(&mut self, function: Option<Span>, end: u32) {
        if self.function != function {
            self.first = 0;
        } else {
            self.first = self.first.min(end);
        }
    }

    fn reaches(self, read: &ReadOrder) -> bool {
        self.function != read.function || self.first <= read.limit
    }
}

#[derive(Default)]
pub(in crate::embedded::tags::fragments) struct WritePaths {
    direct: crate::fx::FxHashMap<Binding, Effects>,
    subtree: crate::fx::FxHashMap<Binding, Effects>,
}

impl WritePaths {
    pub(super) fn record(&mut self, mut path: Binding, function: Option<Span>, end: u32) {
        let effect = Effects {
            function,
            first: end,
        };
        self.direct
            .entry(path.clone())
            .or_insert(effect)
            .include(function, end);
        loop {
            self.subtree
                .entry(path.clone())
                .or_insert(effect)
                .include(function, end);
            let Binding::Property(parent, _) = path else {
                break;
            };
            path = *parent;
        }
    }

    fn overlaps(&self, mut path: &Binding, read: &ReadOrder) -> bool {
        if self
            .subtree
            .get(path)
            .is_some_and(|effect| effect.reaches(read))
        {
            return true;
        }
        while let Binding::Property(parent, _) = path {
            path = parent;
            if self
                .direct
                .get(path)
                .is_some_and(|effect| effect.reaches(read))
            {
                return true;
            }
        }
        false
    }
}

impl SqlTagNames {
    pub(in crate::embedded) fn awaited_result(&self, span: (u32, u32)) -> Option<u32> {
        self.fragments.awaited.get(&span).copied()
    }

    pub(in crate::embedded) fn query_data(
        &self,
        read: &Read<'_, '_>,
        results: &crate::fx::FxHashSet<u32>,
    ) -> Option<bool> {
        let facts = &self.fragments;
        if read.called || results.is_empty() {
            return None;
        }
        let mut confirmed = false;
        for path in facts.projections(facts.key(read), false)? {
            let root = path.root();
            if let Binding::Literal(id) = root {
                if !results.contains(id) {
                    return None;
                }
                confirmed = true;
                let order = facts.calls.order(read.root.span.start, *id);
                if facts.non_plain_subtrees.overlaps(&path, &order) {
                    return Some(false);
                }
            } else if !facts.parameters.contains(root) && !facts.plain_writes.contains(root) {
                return None;
            }
        }
        confirmed.then_some(true)
    }
}
