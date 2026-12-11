use super::{CategoryCoverage, SchemaCoverageCategory, SchemaRelation, SchemaState};

impl SchemaState {
    /// Look up a relation by exact `(schema, name)`.
    pub fn relation(&self, schema: &str, name: &str) -> Option<&SchemaRelation> {
        self.relations.get(&(schema.to_string(), name.to_string()))
    }

    /// Look up per-category coverage for a relation.
    pub fn coverage(
        &self,
        schema: &str,
        name: &str,
        category: SchemaCoverageCategory,
    ) -> Option<&CategoryCoverage> {
        self.relation(schema, name)
            .map(|rel| rel.coverage.category(category))
    }

    /// Whether any live relation partitions or inherits from `(schema, name)`.
    pub fn has_descendants(&self, schema: &str, name: &str) -> bool {
        let target = (schema.to_string(), name.to_string());
        self.relations.values().any(|rel| {
            rel.partition_of.as_ref() == Some(&target) || rel.inherited_from.contains(&target)
        })
    }

    /// Parents whose ordinary scans may include a child with uncertain presence or edges.
    pub fn possible_inheritance_parents(&self) -> impl Iterator<Item = &(String, String)> {
        self.possible_tables.values().flatten().chain(
            self.relations
                .values()
                .flat_map(SchemaRelation::possible_inheritance_parents),
        )
    }

    pub(super) fn rename_possible_parent(
        &mut self,
        old: &(String, String),
        new: &(String, String),
    ) {
        if self.possibly_removed_tables.remove(old) {
            self.possibly_removed_tables.insert(new.clone());
        }
        if let Some(parents) = self.possible_tables.remove(old) {
            self.possible_tables
                .entry(new.clone())
                .or_default()
                .extend(parents);
        }
        for parents in self.possible_tables.values_mut() {
            if parents.remove(old) {
                parents.insert(new.clone());
            }
        }
    }
}
