use super::live::{LiveColumn, LiveTable, LiveTables};
use no_mistakes_postgres_engine::{parse_postgres_expression, SchemaCatalog, SqlSchemaFileFacts};
use no_mistakes_postgres_sql::idents::{
    collect_column_identities, parse_relation_identity, relation_part_key, relation_suffix_key,
};
use std::borrow::Cow;
use std::collections::{btree_map::Entry, BTreeSet};
use std::sync::Arc;

mod changes;
use changes::MigrationChanges;

pub(crate) fn before_migrations<'a>(
    catalog: &'a SchemaCatalog,
    schema: &[&'a SqlSchemaFileFacts],
) -> anyhow::Result<LiveTables<'a>> {
    let namespace = catalog.declared_schema().map(relation_part_key);
    let mut tables = LiveTables {
        namespace: namespace.clone(),
        complete_baseline: catalog.can_audit_table_names(),
        ..Default::default()
    };
    for table in catalog.tables() {
        let Some(mut key) = parse_relation_identity(&table.name) else {
            continue;
        };
        if let Some(schema) = namespace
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
                alternate_sources: Vec::new(),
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
            unreplayed_drops: Default::default(),
            temporary: false,
            identity: Default::default(),
            guarded_drop: false,
            placements: Default::default(),
            possibly_dropped: false,
            creation_uncertain: false,
        });
    }
    for file in super::live::ordered_schema(schema).into_iter().rev() {
        for event in file.schema_events.iter().rev() {
            super::live::rename::column(&mut tables, file, event, true);
        }
    }
    let changes = MigrationChanges::collect(schema, namespace.as_deref(), &tables);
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
    changes.rewind_moves(&mut tables);
    let baseline_tables: BTreeSet<String> = tables
        .keys()
        .filter(|k| !k.starts_with("pg_temp.") && !changes.has_guarded_create(k))
        .cloned()
        .collect();
    let mut final_views = BTreeSet::new();
    for view in catalog.views() {
        let Some(mut key) = parse_relation_identity(&view.name) else {
            continue;
        };
        if let Some(schema) = namespace
            .as_deref()
            .filter(|_| relation_suffix_key(&key) == key)
        {
            key = format!("{schema}.{key}");
        }
        final_views.insert(key);
    }
    (tables.occupied_views, tables.ordered_view_schemas) =
        super::live::views::reconstruct_initial_views(
            final_views,
            &baseline_tables,
            schema,
            namespace.as_deref(),
        );
    Ok(tables)
}
