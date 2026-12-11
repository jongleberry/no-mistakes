use super::{Category, MigrationLocations, SchemaCatalog};
use no_mistakes_postgres_sql::RelationCoverage;

impl MigrationLocations {
    pub(super) fn add_primary_key(&mut self, table: &str, coverage: &RelationCoverage) {
        if !coverage.constraints.is_proven() && coverage.primary_key_proven() {
            self.known_primary_keys.insert(table.to_owned());
        }
    }
}

impl SchemaCatalog {
    #[doc(hidden)]
    pub fn shape_primary_key_known(&self, table: &str) -> bool {
        self.shape_category_known(table, Category::Constraints)
            || self.locations.shape.known_primary_keys.contains(table)
    }
}
