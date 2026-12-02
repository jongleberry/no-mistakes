use super::live::{LiveColumn, LiveTable, LiveTables};
use crate::codebase::postgres::idents::{
    parse_relation_identity, relation_part_key, relation_suffix_key,
};
use crate::codebase::postgres::{SchemaCatalog, SqlSchemaFileFacts};
use std::collections::BTreeSet;

mod changes;
use changes::MigrationChanges;

pub(crate) fn before_migrations<'a>(
    catalog: &'a SchemaCatalog,
    schema: &[&SqlSchemaFileFacts],
) -> LiveTables<'a> {
    let changes = MigrationChanges::collect(schema);
    let schema = catalog.declared_schema().map(relation_part_key);
    let mut tables = LiveTables::new();
    for table in catalog.tables() {
        let Some(mut key) = parse_relation_identity(&table.name) else {
            continue;
        };
        if let Some(schema) = schema
            .as_deref()
            .filter(|_| relation_suffix_key(&key) == key)
        {
            key = format!("{schema}.{key}");
        }
        let columns = table
            .columns
            .iter()
            .map(|column| LiveColumn {
                name: column.name.as_str(),
                generated: column.generated.is_some(),
                generated_after_guard: None,
            })
            .collect();
        tables.insert(
            key,
            LiveTable {
                name: table.name.as_str(),
                columns,
                complete: true,
                ordered: table
                    .columns
                    .iter()
                    .enumerate()
                    .all(|(index, column)| column.ordinal_position as usize == index + 1),
                temporary: false,
            },
        );
    }
    let mut seen = BTreeSet::new();
    let ambiguous: BTreeSet<_> = tables
        .keys()
        .map(|key| relation_suffix_key(key))
        .filter(|suffix| !seen.insert(*suffix))
        .map(str::to_owned)
        .collect();
    tables.retain(|key, table| {
        changes.restore_baseline(key, table, !ambiguous.contains(relation_suffix_key(key)))
    });
    tables
}
