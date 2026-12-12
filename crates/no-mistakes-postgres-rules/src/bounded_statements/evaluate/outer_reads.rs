use super::super::arrays::{has_column_order, visible_name};
use no_mistakes_postgres_engine::statements::{SqlBareRead, SqlBareTable};
use no_mistakes_postgres_engine::SchemaCatalog;

/// Columns every table has without the catalog listing them.
const SYSTEM_COLUMNS: &[&str] = &["ctid", "tableoid", "xmin", "xmax", "cmin", "cmax"];

#[derive(PartialEq, Eq)]
enum Owner {
    Local,
    Outer,
    Unknown,
}

pub(super) fn may_read_outer(reads: &[SqlBareRead], catalog: &SchemaCatalog) -> bool {
    reads.iter().any(|read| match owner(read, catalog) {
        Owner::Outer => true,
        Owner::Local => false,
        // An alias list can hide an otherwise local column. Require the underlying layout
        // before accepting a per-query cap, while preserving the unaliased fallback.
        Owner::Unknown => read
            .tables
            .iter()
            .any(|table| !table.column_aliases.is_empty()),
    })
}

pub(super) fn reads_outer(read: &SqlBareRead, catalog: &SchemaCatalog) -> bool {
    owner(read, catalog) == Owner::Outer
}

fn owner(read: &SqlBareRead, catalog: &SchemaCatalog) -> Owner {
    if SYSTEM_COLUMNS.contains(&read.column.as_str()) {
        return Owner::Local;
    }
    let mut owner = Owner::Outer;
    for table in &read.tables {
        match owns_column(table, &read.column, catalog) {
            Some(true) => return Owner::Local,
            Some(false) => {}
            None => owner = Owner::Unknown,
        }
    }
    owner
}

fn owns_column(table: &SqlBareTable, requested: &str, catalog: &SchemaCatalog) -> Option<bool> {
    let relation = catalog.bounded_proof_relation(&table.name)?;
    let aliases = &table.column_aliases;
    if !aliases.is_empty()
        && (aliases.len() > relation.columns.len()
            || !has_column_order(&relation.columns)
            || !catalog.has_column_inventory(&relation.name))
    {
        return None;
    }
    if relation
        .columns
        .iter()
        .enumerate()
        .any(|(index, column)| visible_name(column, aliases, index) == requested)
    {
        return Some(true);
    }
    catalog
        .has_column_inventory(&relation.name)
        .then_some(false)
}
