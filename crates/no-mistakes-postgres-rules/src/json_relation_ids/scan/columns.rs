use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog, SqlWriteColumns};
use no_mistakes_postgres_sql::statements::SqlJsonWriteFact;

pub(super) fn runtime_column<'a>(
    catalog: &'a SchemaCatalog,
    write: &SqlJsonWriteFact,
) -> Option<&'a str> {
    if write.column.is_some() || !matches!(write.written_columns, SqlWriteColumns::Positional(_)) {
        return None;
    }
    let index = write.column_index?;
    positional_column(catalog.runtime_table_columns(&write.table)?, index)
}

pub(super) fn positional_column(columns: &[CatalogColumn], index: usize) -> Option<&str> {
    columns
        .iter()
        .find(|column| column.ordinal_position as usize == index + 1)
        .map(|column| column.name.as_str())
}

pub(super) fn writes_column(write: &SqlJsonWriteFact, table: &CatalogTable, mapped: &str) -> bool {
    match &write.written_columns {
        SqlWriteColumns::Named(columns) => columns.iter().any(|column| column == mapped),
        SqlWriteColumns::Positional(Some(width)) => table.columns.iter().any(|column| {
            column.name == mapped
                && column.ordinal_position > 0
                && column.ordinal_position as usize <= *width
        }),
        _ => false,
    }
}
