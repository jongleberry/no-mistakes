//! Follow each alternative of a row or column through the same aliases
//! used to project writes. Preserve the suffix through destructuring.
use super::{Binding, FragmentBindings, Key};

impl FragmentBindings {
    pub(super) fn projections(&self, key: Key, writing: bool) -> Option<Vec<Binding>> {
        let mut pending = vec![(key, Vec::new())];
        let mut paths = Vec::new();
        let mut seen = crate::fx::FxHashSet::default();
        while let Some((key, mut fields)) = pending.pop() {
            // A read needs every alternative to be data. For writes each
            // possible alias matters independently, even after reassignment.
            if writing && key.0 {
                continue;
            }
            if !writing && (key.0 || self.keys.contains(&key)) {
                return None;
            }
            if !seen.insert((key.clone(), fields.clone())) {
                continue;
            }
            if let Some(aliases) = self.aliases.get(&key) {
                if !writing && self.objects.contains_key(&key) {
                    return None;
                }
                for source in aliases {
                    pending.push((source.clone(), fields.clone()));
                }
            } else if let Binding::Property(parent, name) = key.1 {
                if seen.len() >= 256 {
                    if !writing {
                        return None;
                    }
                    // A long chain cannot erase a write. Continue following
                    // aliases, widening the effect instead of growing paths.
                    fields.clear();
                } else {
                    fields.push(name);
                }
                pending.push(((false, *parent), fields));
            } else {
                let mut path = key.1;
                for field in fields.into_iter().rev() {
                    path = Binding::Property(Box::new(path), field);
                }
                paths.push(path);
            }
        }
        Some(paths)
    }
}
