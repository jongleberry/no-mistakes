use super::{names, CatalogCoverage, SchemaCatalog};
use no_mistakes_postgres_sql::SchemaCoverageCategory;

impl SchemaCatalog {
    pub(crate) fn observed_columns(&self, name: &str) -> bool {
        self.has_column_inventory(name)
            && !self
                .unknown_columns
                .contains(&names::normalize_table_name(name))
    }

    /// Whether this catalog supplies final-schema evidence for one replay coverage category.
    /// Ordering coverage proves column and key metadata for the target table; it never proves
    /// the remaining object inventories it omits.
    pub fn resolves_replay_category(
        &self,
        target: Option<&(String, String)>,
        category: SchemaCoverageCategory,
    ) -> bool {
        let Some((schema, name)) = target else {
            return false;
        };
        if self
            .schema
            .as_deref()
            .is_some_and(|selected| selected != schema)
        {
            return false;
        }
        let key = names::normalize_table_name(&super::from_state::format_relation_key(
            schema,
            name,
            self.schema.as_deref(),
        ));
        if !self.model_tables.contains_key(&key) {
            return false;
        }
        self.coverage == CatalogCoverage::Ordering
            && match category {
                SchemaCoverageCategory::Columns => !self.unknown_columns.contains(&key),
                SchemaCoverageCategory::Indexes => true,
                _ => false,
            }
    }

    /// Ordering evidence closes a replay gap only when nothing replay proves
    /// contradicts it: an opaque mutation invalidating the same category means
    /// the snapshot may predate or postdate the change, and a row whose types
    /// or column inventory contradict statically replayed columns is a stale
    /// pre-migration snapshot rather than final evidence.
    pub fn resolves_replay_category_replay_aware(
        &self,
        state: &no_mistakes_postgres_sql::SchemaState,
        target: Option<&(String, String)>,
        category: SchemaCoverageCategory,
    ) -> bool {
        if !self.resolves_replay_category(target, category) {
            return false;
        }
        let Some((schema, name)) = target else {
            return false;
        };
        let Some(relation) = state
            .relations
            .get(&(schema.clone(), name.clone()))
            .filter(|relation| !relation.temporary)
        else {
            return false;
        };
        if relation.coverage.category(category).is_mutation_unknown() {
            return false;
        }
        if category != SchemaCoverageCategory::Columns {
            return true;
        }
        let key = names::normalize_table_name(&super::from_state::format_relation_key(
            schema,
            name,
            self.schema.as_deref(),
        ));
        let Some(table) = self.model_tables.get(&key) else {
            return false;
        };
        !relation.columns_known_to_replay().any(|(_, column)| {
            let replayed = super::from_state::convert_column(column, 0, self.schema.as_deref());
            match table.columns.iter().find(|row| row.name == column.name) {
                None => true,
                Some(row) => {
                    super::from_state::normalize_type(&row.data_type)
                        != super::from_state::normalize_type(&replayed.data_type)
                }
            }
        })
    }
}
