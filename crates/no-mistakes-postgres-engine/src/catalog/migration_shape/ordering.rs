use super::{Category, SchemaCatalog};

impl SchemaCatalog {
    /// Whether ordering-coverage evidence contributed to this table's column
    /// inventory. Ordering rows prove names and types but never carry comments
    /// or enum definitions, so scanners must not treat those facets as absent.
    pub fn shape_ordering_columns(&self, table: &str) -> bool {
        self.locations.shape.ordering_columns.contains_key(table)
    }

    /// Whether this column's inventory entry came from ordering-coverage
    /// evidence alone, without replay-proven migration facts backing it.
    pub fn shape_ordering_column(&self, table: &str, column: &str) -> bool {
        self.locations
            .shape
            .ordering_columns
            .get(table)
            .is_some_and(|columns| columns.contains(column))
    }

    /// Whether any table's column inventory came from ordering-coverage evidence.
    pub fn shape_has_ordering_columns(&self) -> bool {
        !self.locations.shape.ordering_columns.is_empty()
    }

    fn shape_target_key(&self, target: &(String, String)) -> Option<String> {
        if self
            .schema
            .as_deref()
            .is_some_and(|selected| selected != target.0)
        {
            return None;
        }
        Some(crate::catalog::from_state::format_relation_key(
            &target.0,
            &target.1,
            self.schema.as_deref(),
        ))
    }

    /// Whether the projected evidence covers one replay coverage category for
    /// the target, including ordering overlay fills but excluding tables whose
    /// snapshot contradicted replay-proven migration facts.
    pub fn shape_replay_category_known(
        &self,
        target: &(String, String),
        category: Category,
    ) -> bool {
        let Some(table) = self.shape_target_key(target) else {
            return false;
        };
        if let Some(observed) = &self.locations.shape.ordering_tables {
            if !observed.contains(&table) {
                return false;
            }
            // Ordering evidence clears a gap only where the overlay itself
            // merged final evidence for the category: the resolved set is
            // exactly what the mutation and staleness guards accepted, so a
            // table replay never projects — or a category ordering never
            // carries — keeps its gap instead of appearing vacuously covered.
            return self
                .locations
                .shape
                .ordering_resolved
                .get(target)
                .is_some_and(|categories| categories.contains(&category));
        }
        self.shape_category_known(&table, category)
    }

    pub fn shape_ordering_columns_for(&self, target: &(String, String)) -> bool {
        self.shape_target_key(target)
            .is_some_and(|table| self.shape_ordering_columns(&table))
    }
}
