use super::{catalog_key, GeneratedTable, GeneratedTableColumns};

impl GeneratedTableColumns {
    /// Whether a tracked relation with this unqualified identity satisfies a write check.
    pub fn any_candidate(&self, name: &str, matches: impl FnMut(&GeneratedTable) -> bool) -> bool {
        self.relations
            .get(&catalog_key(name))
            .into_iter()
            .flatten()
            .filter_map(|key| self.tables.get(key))
            .any(matches)
    }
}
