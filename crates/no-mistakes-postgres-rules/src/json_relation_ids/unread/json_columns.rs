//! What the catalog says about the columns that a write may put JSON into.
use crate::relational_storage::{enum_keys, may_hold_json};
use no_mistakes_postgres_engine::catalog::{CatalogColumn, CatalogTable};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::sql_names::{decoded_parts, normalize_identifier};
use std::collections::BTreeSet;

pub struct JsonColumns<'a> {
    catalog: Option<&'a SchemaCatalog>,
    enums: BTreeSet<String>,
}

impl<'a> JsonColumns<'a> {
    pub fn new(catalog: Option<&'a SchemaCatalog>) -> Self {
        let enums = catalog.map(enum_keys).unwrap_or_default();
        Self { catalog, enums }
    }

    /// A name without a schema also finds the only table that has it: a catalog
    /// from migrations does not always say which schema such a name means.
    fn table(&self, name: &str) -> Option<&'a CatalogTable> {
        let catalog = self.catalog?;
        let bare = || (decoded_parts(name).len() == 1).then(|| catalog.relation(name));
        catalog.proven_relation(name).or_else(|| bare().flatten())
    }

    /// True only when every column of `table` is known and none can hold JSON.
    pub(super) fn table_has_none(&self, table: &str) -> bool {
        self.table(table).is_some_and(|found| {
            !found.columns.is_empty()
                && (self.catalog).is_some_and(|catalog| {
                    catalog.has_column_inventory(&found.name)
                        // Migrations and the database disagree about such a column.
                        && catalog.skipped().columns(&found.name).is_none()
                })
                && (found.columns.iter()).all(|column| !self.is_json(column))
        })
    }

    /// False only when `column` is known and cannot hold JSON.
    pub(super) fn may_hold(&self, table: &str, column: &str) -> bool {
        let name = normalize_identifier(column);
        self.table(table)
            .and_then(|found| found.columns.iter().find(|column| column.name == name))
            .is_none_or(|column| self.is_json(column))
    }

    fn is_json(&self, column: &CatalogColumn) -> bool {
        column.type_uncertainty.is_some() || may_hold_json(&column.data_type, &self.enums)
    }
}
