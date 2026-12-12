use super::{Category, MigrationLocations, SchemaCatalog};
use no_mistakes_postgres_sql::RelationCoverage;

impl MigrationLocations {
    pub(super) fn add_constraint_coverage(&mut self, table: &str, coverage: &RelationCoverage) {
        if !coverage.constraints.is_proven() {
            if coverage.primary_key_proven() {
                self.known_primary_keys.insert(table.to_owned());
            }
            if coverage.non_primary_constraints_proven() {
                self.known_non_primary_constraints.insert(table.to_owned());
            }
        }
    }
}

impl SchemaCatalog {
    #[doc(hidden)]
    pub fn shape_primary_key_known(&self, table: &str) -> bool {
        self.shape_category_known(table, Category::Constraints)
            || self.locations.shape.known_primary_keys.contains(table)
    }

    #[doc(hidden)]
    pub fn shape_non_primary_constraints_known(&self, table: &str) -> bool {
        self.shape_category_known(table, Category::Constraints)
            || self
                .locations
                .shape
                .known_non_primary_constraints
                .contains(table)
    }
}
