use super::super::arrays::{has_column_order, visible_name};
use no_mistakes_postgres_engine::statements::SqlBareRead;
use no_mistakes_postgres_engine::SchemaCatalog;

/// Columns every table has without the catalog listing them.
const SYSTEM_COLUMNS: &[&str] = &["ctid", "tableoid", "xmin", "xmax", "cmin", "cmax"];

/// Whether a subquery reads the query around it: a bare column that none of the base tables it
/// could belong to has, so PostgreSQL resolves it outward. A table the catalog does not
/// describe may have it, and is taken to.
pub(super) fn reads_outer(reads: &[SqlBareRead], catalog: &SchemaCatalog) -> bool {
    reads.iter().any(|read| {
        !SYSTEM_COLUMNS.contains(&read.column.as_str())
            && read.tables.iter().all(|table| {
                catalog
                    .bounded_proof_relation(&table.name)
                    .is_some_and(|relation| {
                        let aliases = &table.column_aliases;
                        catalog.has_column_inventory(&relation.name)
                            && aliases.len() <= relation.columns.len()
                            && (aliases.is_empty() || has_column_order(&relation.columns))
                            && relation.columns.iter().enumerate().all(|(index, column)| {
                                visible_name(column, aliases, index) != read.column
                            })
                    })
            })
    })
}
