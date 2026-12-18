use super::{FxHashSet, Uses};
impl Uses {
    pub(crate) fn finish(
        mut self,
        domains: &mut super::super::Domains,
        spreads: Vec<(String, String)>,
    ) -> FxHashSet<String> {
        for (name, start, end, array) in self.elements {
            if self
                .references
                .get(&name)
                .is_some_and(|refs| refs.range(start..end).next().is_some())
            {
                self.unsafe_names.insert(array);
            }
        }
        for (name, id, start, end) in self.locals {
            if !self
                .references
                .get(&name)
                .is_some_and(|refs| refs.range(start..end).next().is_some())
            {
                domains.stable_locals.insert(id);
            }
        }
        // Spreading copies references. A write through any copy invalidates
        // the shared rows in its sources, including transitive spreads.
        for (copy, source) in spreads.iter().rev() {
            if domains.exported.contains(copy) {
                domains.exported.insert(source.clone());
            }
            if self.unsafe_names.contains(copy) {
                self.unsafe_names.insert(source.clone());
            }
        }
        for (copy, source) in spreads {
            if domains.exported.contains(&source) {
                domains.exported.insert(copy);
            }
        }
        domains.guards = self.guards;
        self.unsafe_names
    }
}
