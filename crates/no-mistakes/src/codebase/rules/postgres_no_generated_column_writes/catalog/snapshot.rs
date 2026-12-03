use super::live::{LiveColumn, LiveTable, LiveTables};
use crate::codebase::postgres::idents::{
    collect_column_identities, parse_relation_identity, relation_part_key, relation_suffix_key,
};
use crate::codebase::postgres::{parse_postgres_expression, SchemaCatalog, SqlSchemaFileFacts};
use std::borrow::Cow;
use std::collections::{btree_map::Entry, BTreeSet};
use std::sync::Arc;

mod changes;
use changes::MigrationChanges;

pub(crate) fn before_migrations<'a>(
    catalog: &'a SchemaCatalog,
    schema: &[&SqlSchemaFileFacts],
) -> anyhow::Result<LiveTables<'a>> {
    let namespace = catalog.declared_schema().map(relation_part_key);
    let changes = MigrationChanges::collect(schema, namespace.as_deref());
    let schema = namespace;
    let mut tables = LiveTables {
        namespace: schema.clone(),
        ..Default::default()
    };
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
                generated_sources: Cow::Owned(
                    column
                        .generated_expression
                        .as_deref()
                        .and_then(parse_postgres_expression)
                        .map(|expr| collect_column_identities(&expr))
                        .unwrap_or_default(),
                ),
            })
            .collect();
        let entry = match tables.entry(key) {
            Entry::Occupied(entry) => {
                anyhow::bail!("duplicate table identity {}", entry.key());
            }
            Entry::Vacant(entry) => entry,
        };
        let ordered = table
            .columns
            .iter()
            .enumerate()
            .all(|(index, column)| column.ordinal_position as usize == index + 1);
        let catalog_order = ordered.then(|| {
            Arc::new(
                table
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(index, column)| (column.name.as_str(), index))
                    .collect(),
            )
        });
        entry.insert(LiveTable {
            name: table.name.as_str(),
            columns,
            complete: true,
            ordered,
            catalog_order,
            unreplayed_drops: BTreeSet::new(),
            temporary: false,
            can_qualify: false,
            creation_uncertain: false,
            visible_by_bare: false,
        });
    }
    let distinct_keys: BTreeSet<String> = tables
        .keys()
        .map(String::as_str)
        .chain(changes.qualified_keys())
        .map(str::to_owned)
        .collect();
    let mut seen = BTreeSet::new();
    let ambiguous: BTreeSet<_> = distinct_keys
        .iter()
        .map(|key| relation_suffix_key(key))
        .filter(|suffix| !seen.insert(*suffix))
        .map(str::to_owned)
        .collect();
    tables.retain(|key, table| {
        changes.restore_baseline(key, table, !ambiguous.contains(relation_suffix_key(key)))
    });
    Ok(tables)
}
