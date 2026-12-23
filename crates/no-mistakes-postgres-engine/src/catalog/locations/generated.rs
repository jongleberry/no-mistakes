use super::CatalogLocations;
use no_mistakes_postgres_sql::SchemaRelation;

/// Generated columns of a replayed table whose column list is unknown.
#[derive(Debug, Clone)]
pub(in crate::catalog) enum ReplayedGenerated {
    /// Name and expression of every generated column.
    Known(Vec<(String, Option<String>)>),
    /// File and line of the first statement that may have changed them.
    UnknownSince(String, usize),
}

impl CatalogLocations {
    pub(super) fn record_generated_columns(&mut self, key: String, relation: &SchemaRelation) {
        let generated = match relation.coverage.generated_columns_gap() {
            Some((file, line)) => ReplayedGenerated::UnknownSince(file.to_owned(), line),
            None => ReplayedGenerated::Known(
                relation
                    .columns
                    .iter()
                    .filter(|column| column.generated.is_some())
                    .map(|column| (column.name.clone(), column.generated_expression.clone()))
                    .collect(),
            ),
        };
        self.generated_columns.insert(key, generated);
    }
}

impl crate::catalog::SchemaCatalog {
    fn replayed_generated(&self, table: &str) -> Option<&ReplayedGenerated> {
        self.locations
            .generated_columns
            .get(table)
            .filter(|_| !self.has_column_inventory(table))
    }

    /// Every generated column, when only the rest of the column list is unknown.
    pub(crate) fn kept_generated_columns(
        &self,
        table: &str,
    ) -> Option<&[(String, Option<String>)]> {
        match self.replayed_generated(table)? {
            ReplayedGenerated::Known(columns) => Some(columns),
            ReplayedGenerated::UnknownSince(..) => None,
        }
    }

    pub(crate) fn generated_columns_gap(&self, table: &str) -> Option<(&str, usize)> {
        match self.replayed_generated(table)? {
            ReplayedGenerated::Known(_) => None,
            ReplayedGenerated::UnknownSince(file, line) => Some((file, *line)),
        }
    }
}
