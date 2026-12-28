//! A confirmed executor consumes SQL and returns data. Follow only a single
//! projection back to that call, checking writes at each step along the path.
use super::{Binding, FragmentBindings, Key, Read};
use crate::embedded::tags::SqlTagNames;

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
                    paths.record(receiver.clone().property(field), 0);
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
                paths.record(receiver, 0);
            }
        }
        for (key, end) in std::mem::take(&mut self.call_arguments) {
            if let Some((_, path)) = self.result_path(key) {
                paths.record(path, end);
            }
        }
        self.non_plain_subtrees = paths;
    }

    pub(in crate::embedded::tags::fragments) fn note_arguments(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) {
        if self.awaited.is_empty() {
            return;
        }
        for expr in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
            if let Some(read) = Read::of(expr).or_else(|| Read::base(expr)) {
                if !read.called {
                    self.call_arguments.push((self.key(&read), call.span.end));
                }
            }
        }
    }
}

// Direct writes apply throughout the analysis. A call cannot mutate its
// arguments until they have been evaluated, so index its end offset.
#[derive(Default)]
pub(in crate::embedded::tags::fragments) struct WritePaths {
    direct: crate::fx::FxHashMap<Binding, u32>,
    subtree: crate::fx::FxHashMap<Binding, u32>,
}

impl WritePaths {
    fn record(&mut self, mut path: Binding, at: u32) {
        let first = self.direct.entry(path.clone()).or_insert(at);
        *first = (*first).min(at);
        loop {
            let first = self.subtree.entry(path.clone()).or_insert(u32::MAX);
            if *first <= at {
                break;
            }
            *first = at;
            let Binding::Property(parent, _) = path else {
                break;
            };
            path = *parent;
        }
    }

    fn overlaps(&self, mut path: &Binding, position: u32) -> bool {
        if self.subtree.get(path).is_some_and(|at| *at <= position) {
            return true;
        }
        while let Binding::Property(parent, _) = path {
            path = parent;
            if self.direct.get(path).is_some_and(|at| *at <= position) {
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
        if facts
            .non_plain_subtrees
            .overlaps(&path, read.root.span.start)
        {
            return Some(false);
        }
        (!facts.written.is_empty()).then_some(true)
    }
}
