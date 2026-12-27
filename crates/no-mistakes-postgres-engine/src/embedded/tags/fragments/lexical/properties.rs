//! Project only the requested path. A spread copies properties, not the
//! fragment status of its siblings. Later properties take precedence.
use super::{Binding, Field, FragmentBindings, Key};

impl FragmentBindings {
    // A write through an alias changes the same object. Resolve after collection
    // so closures can refer to aliases declared later. Spreads copy own fields
    // and are not themselves aliases of the source object.
    pub(in crate::embedded::tags::fragments) fn invalidate(
        &mut self,
        mut pending: Vec<(Key, Option<String>)>,
    ) {
        let mut seen = crate::fx::FxHashSet::default();
        while let Some((key, name)) = pending.pop() {
            if !seen.insert((key.clone(), name.clone())) {
                continue;
            }
            if let Some(aliases) = self.aliases.get(&key) {
                pending.extend(aliases.iter().map(|source| (source.clone(), name.clone())));
            }
            if let Binding::Property(parent, property) = &key.1 {
                let owner = (key.0, parent.as_ref().clone());
                let mut search = Search {
                    facts: self,
                    remaining: 256,
                };
                if let Some(Some(source)) = search.field(&owner, property, false) {
                    pending.push((source, name.clone()));
                }
            }
        }
        for (key, name) in seen {
            if let Some(name) = name {
                self.written.entry(key).or_default().insert(name);
            } else {
                self.opaque.insert(key);
            }
        }
    }

    pub(super) fn selected(&self, key: Key, descendants: bool) -> bool {
        if self.keys.contains(&key) {
            return true;
        }
        let mut search = Search {
            facts: self,
            remaining: 256,
        };
        // Only the holder check treats an uncertain selection as a possible
        // fragment. Exact-tag recovery still gets to prove scalar defaults.
        search.check(&key, descendants).unwrap_or(descendants)
    }
}

// Cyclic aliases and excessive expansion are uncertain, never proof of a bind.
struct Search<'a> {
    facts: &'a FragmentBindings,
    remaining: usize,
}

impl Search<'_> {
    fn step(&mut self) -> Option<()> {
        self.remaining = self.remaining.checked_sub(1)?;
        Some(())
    }

    fn check(&mut self, key: &Key, descendants: bool) -> Option<bool> {
        self.step()?;
        if self.facts.keys.contains(key) {
            return Some(true);
        }
        if let Binding::Property(parent, name) = &key.1 {
            let owner = (key.0, parent.as_ref().clone());
            if let Some(source) = self.field(&owner, name, false)? {
                if &source != key {
                    return self.check(&source, descendants);
                }
            }
        }
        if self.facts.opaque.contains(key) || (descendants && self.facts.written.contains_key(key))
        {
            return None;
        }
        for source in self.facts.aliases.get(key).into_iter().flatten() {
            let mut root = &source.1;
            while let Binding::Property(parent, _) = root {
                root = parent;
            }
            if self.facts.imported.contains(root) || self.facts.parameters.contains(root) {
                return None;
            }
            if self.check(source, descendants)? {
                return Some(true);
            }
        }
        if descendants {
            for field in self.facts.objects.get(key).into_iter().flatten() {
                let source = match field {
                    Field::Named(name) => (key.0, key.1.clone().property(name)),
                    Field::Spread(source) => source.clone()?,
                };
                if self.check(&source, true)? {
                    return Some(true);
                }
            }
        }
        Some(false)
    }

    // Outer None means unknown. Some(None) means a known object lacks this
    // field, so an earlier property may still supply it.
    fn field(&mut self, key: &Key, name: &str, required: bool) -> Option<Option<Key>> {
        self.step()?;
        if self.facts.opaque.contains(key)
            || self
                .facts
                .written
                .get(key)
                .is_some_and(|fields| fields.contains(name))
        {
            return None;
        }
        if let Some(fields) = self.facts.objects.get(key) {
            // A literal on one path cannot establish presence or absence
            // for a different return or assignment of the same binding.
            if self.facts.aliases.contains_key(key) {
                return None;
            }
            for field in fields.iter().rev() {
                match field {
                    Field::Named(found) if name == found => {
                        return Some(Some((key.0, key.1.clone().property(name))));
                    }
                    Field::Spread(source) => {
                        if let Some(found) = self.field(source.as_ref()?, name, true)? {
                            return Some(Some(found));
                        }
                    }
                    _ => {}
                }
            }
            return Some(None);
        }
        if let Some(aliases) = self.facts.aliases.get(key) {
            let [source] = aliases.as_slice() else {
                return None;
            };
            return self.field(source, name, true);
        }
        if let Binding::Property(parent, property) = &key.1 {
            let owner = (key.0, parent.as_ref().clone());
            if let Some(source) = self.field(&owner, property, required)? {
                if &source != key {
                    return self.field(&source, name, true);
                }
                return None;
            }
        }
        (!required).then_some(None)
    }
}
