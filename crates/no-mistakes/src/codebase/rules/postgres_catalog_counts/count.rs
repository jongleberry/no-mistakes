use super::options::{Kind, Shape};
use crate::codebase::postgres::{decoded_parts, CatalogTable, SchemaCatalog};
use std::collections::BTreeSet;

pub(super) fn objects(catalog: &SchemaCatalog, shape: &Shape) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for table in catalog.logical_tables() {
        for name in select(table, shape) {
            if !shape.exclude.iter().any(|pattern| pattern.is_match(&name)) {
                names.insert(name);
            }
        }
    }
    names
}

fn select(table: &CatalogTable, shape: &Shape) -> Vec<String> {
    let matches = |name: &str| {
        shape
            .pattern
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(name))
    };
    let table_match = match &shape.kind {
        Kind::Tables => true,
        Kind::TableColumns { columns } => columns
            .iter()
            .all(|name| table.columns.iter().any(|column| column.name == *name)),
        Kind::TableName { .. } => matches(&decoded_parts(&table.name).join(".")),
        Kind::TableIndexCount { above } => table.indexes.len() > *above,
        Kind::ColumnName { .. } => {
            return table
                .columns
                .iter()
                .filter(|column| matches(&column.name))
                .map(|column| member_name(table, &column.name))
                .collect()
        }
        Kind::Triggers => {
            return table
                .triggers
                .iter()
                .map(|trigger| member_name(table, &trigger.name))
                .collect()
        }
        Kind::Indexes => {
            return table
                .indexes
                .iter()
                .map(|index| member_name(table, &index.name))
                .collect()
        }
    };
    table_match
        .then(|| table.name.clone())
        .into_iter()
        .collect()
}

fn member_name(table: &CatalogTable, name: &str) -> String {
    if name.contains(['.', '"']) {
        return format!("{}.\"{}\"", table.name, name.replace('"', "\"\""));
    }
    format!("{}.{}", table.name, name)
}
