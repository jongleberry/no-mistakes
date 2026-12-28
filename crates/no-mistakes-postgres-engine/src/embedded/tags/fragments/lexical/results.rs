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
            if let Binding::Literal(id) = key.1 {
                let mut path = Binding::Literal(id);
                for field in fields.into_iter().rev() {
                    path = Binding::Property(Box::new(path), field);
                }
                return Some((id, path));
            }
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
        let mut paths = crate::fx::FxHashMap::default();
        let mut record = |mut path: Binding| {
            paths.insert(path.clone(), true);
            while let Binding::Property(parent, _) = path {
                path = *parent;
                if paths.contains_key(&path) {
                    break;
                }
                paths.insert(path.clone(), false);
            }
        };
        for (key, writes) in &self.written {
            let Some((_, receiver)) = self.result_path(key.clone()) else {
                continue;
            };
            for (field, write) in writes {
                if !write.plain {
                    record(receiver.clone().property(field));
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
                record(receiver);
            }
        }
        self.non_plain_subtrees = paths;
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
    ) -> bool {
        let facts = &self.fragments;
        if read.called || results.is_empty() || facts.written.is_empty() {
            return false;
        }
        let Some((id, mut path)) = facts.result_path(facts.key(read)) else {
            return false;
        };
        if !results.contains(&id) || facts.non_plain_subtrees.contains_key(&path) {
            return false;
        }
        while let Binding::Property(parent, _) = path {
            path = *parent;
            if facts.non_plain_subtrees.get(&path) == Some(&true) {
                return false;
            }
        }
        true
    }
}
