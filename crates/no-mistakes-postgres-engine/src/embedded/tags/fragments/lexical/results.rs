//! A confirmed executor consumes SQL and returns data. Follow only a single
//! projection back to that call, checking writes at each step along the path.
use super::calls::ReadOrder;
use super::{Binding, FragmentBindings, Key, Read};
use crate::embedded::tags::SqlTagNames;
use oxc_span::Span;

impl FragmentBindings {
    // Preserve the full suffix while following aliases, including aliases of
    // intermediate properties. Reads and writes must use the same row identity.
    fn result_path(&self, mut key: Key) -> Option<(u32, Binding)> {
        let mut fields = Vec::new();
        let mut seen = crate::fx::FxHashSet::default();
        loop {
            if self.keys.contains(&key) {
                return None;
            }
            if let Some(aliases) = self.aliases.get(&key) {
                let [source] = aliases.as_slice() else {
                    return None;
                };
                if source.0 || self.objects.contains_key(&key) || !seen.insert(source) {
                    return None;
                }
                key = source.clone();
            } else if let Binding::Literal(id) = key.1 {
                let mut path = Binding::Literal(id);
                for field in fields.into_iter().rev() {
                    path = Binding::Property(Box::new(path), field);
                }
                return Some((id, path));
            } else if let Binding::Property(parent, name) = key.1 {
                // Bound recursive Binding operations independently of alias count.
                if fields.len() == 256 {
                    return None;
                }
                fields.push(name);
                key = (false, *parent);
            } else {
                return None;
            }
        }
    }

    // An exact write affects every descendant. A prefix affects only reads
    // that include its entire subtree, so a sibling stays usable as bind data.
    pub(super) fn index_non_plain_subtrees(&mut self) {
        let mut paths = WritePaths::default();
        for (key, writes) in &self.written {
            let Some((_, receiver)) = self.result_path(key.clone()) else {
                continue;
            };
            for (field, write) in writes {
                if !write.plain {
                    paths.record(receiver.clone().property(field), None, 0);
                }
            }
        }
        for key in &self.opaque {
            // The awaited call itself is opaque until the scope walk confirms
            // the executor. Only a write through a binding invalidates its data.
            if key.0 || matches!(key.1, Binding::Literal(_)) {
                continue;
            }
            if let Some((_, receiver)) = self.result_path(key.clone()) {
                paths.record(receiver, None, 0);
            }
        }
        for (key, function, end) in std::mem::take(&mut self.calls.arguments) {
            if let Some((_, path)) = self.result_path(key) {
                paths.record(path, function, end);
            }
        }
        self.non_plain_subtrees = paths;
    }
}

// Source order is meaningful only inside one function. With effects in two
// functions at least one is unordered relative to any particular read.
// Keep two distinct ends so a loop can exclude the call consuming this
// argument and still see a later setter from the previous iteration.
#[derive(Clone, Copy)]
struct Effects {
    function: Option<Span>,
    first: u32,
    second: u32,
}

impl Effects {
    fn include(&mut self, function: Option<Span>, end: u32) {
        if self.function != function {
            self.first = 0;
        } else if end < self.first {
            self.second = self.first;
            self.first = end;
        } else if end != self.first {
            self.second = self.second.min(end);
        }
    }

    fn reaches(self, read: &ReadOrder) -> bool {
        if self.first == 0 || self.function != read.function {
            return true;
        }
        let end = if self.first == read.enclosing {
            self.second
        } else {
            self.first
        };
        end <= read.limit
    }
}

#[derive(Default)]
pub(in crate::embedded::tags::fragments) struct WritePaths {
    direct: crate::fx::FxHashMap<Binding, Effects>,
    subtree: crate::fx::FxHashMap<Binding, Effects>,
}

impl WritePaths {
    fn record(&mut self, mut path: Binding, function: Option<Span>, end: u32) {
        let effect = Effects {
            function,
            first: end,
            second: u32::MAX,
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
        let (id, path) = facts.result_path(facts.key(read))?;
        if !results.contains(&id) {
            return None;
        }
        let order = facts.calls.order(read.root.span.start, id);
        if facts.non_plain_subtrees.overlaps(&path, &order) {
            return Some(false);
        }
        (!facts.written.is_empty()).then_some(true)
    }
}
