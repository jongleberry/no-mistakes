//! A confirmed executor consumes SQL and returns data. Follow only a single
//! projection back to that call, checking writes at each step along the path.
use super::{Binding, Read};
use crate::embedded::tags::SqlTagNames;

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
        let mut key = facts.key(read);
        let mut selected = None;
        // Fail closed on cycles and overly deep paths, as in field projection.
        for _ in 0..256 {
            // An alias keeps the same selected field. Check the original
            // receiver too, since another alias may have written through it.
            if selected.as_ref().is_some_and(|name: &String| {
                facts
                    .written
                    .get(&key)
                    .and_then(|fields| fields.get(name))
                    .is_some_and(|writes| !writes.plain)
            }) {
                return false;
            }
            if let Binding::Literal(id) = &key.1 {
                return results.contains(id);
            }
            if facts.opaque.contains(&key) || facts.keys.contains(&key) {
                return false;
            }
            if let Some(aliases) = facts.aliases.get(&key) {
                let [source] = aliases.as_slice() else {
                    return false;
                };
                if source.0 || facts.objects.contains_key(&key) {
                    return false;
                }
                key = source.clone();
                continue;
            }
            let Binding::Property(parent, name) = key.1 else {
                return false;
            };
            key = (false, *parent);
            selected = Some(name);
        }
        false
    }
}
