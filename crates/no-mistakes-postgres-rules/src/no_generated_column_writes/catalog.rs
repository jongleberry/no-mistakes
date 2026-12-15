use super::ExtraGeneratedColumn;
use no_mistakes_postgres_sql::dml::{GeneratedTable, GeneratedTableColumns};

mod configured;
mod live;
mod snapshot;
pub(super) use live::{
    has_view_events, live_tables, preceding_view_events, tables_before, LiveTables, UnresolvedAdd,
};
pub(super) use snapshot::before_migrations;

pub(super) fn catalog_from_tables(
    tables: &LiveTables<'_>,
    extra: &[ExtraGeneratedColumn],
) -> GeneratedTableColumns {
    let mut catalog = empty_catalog_for_tables(tables);
    for (key, table) in tables.iter() {
        let generated = table
            .columns
            .iter()
            .filter(|column| column.generated)
            .map(|column| column.name.to_string())
            .collect::<std::collections::BTreeSet<_>>();
        if generated.is_empty()
            && !table
                .columns
                .iter()
                .any(|column| column.generated_after_guard == Some(true))
        {
            continue;
        }
        catalog.insert_table_with_key(
            key,
            GeneratedTable {
                name: catalog.display_name(key, table.name),
                generated,
                column_order: table.has_known_order().then(|| {
                    table
                        .columns
                        .iter()
                        .map(|column| column.name.to_string())
                        .collect()
                }),
            },
        );
    }
    for extra in extra {
        if extra.table.is_empty() || extra.column.is_empty() {
            continue;
        }
        let Some(key) = configured::relation(tables, &extra.table) else {
            continue;
        };
        let base = no_mistakes_postgres_sql::idents::relation_suffix_name(&key);
        catalog.register_relation(&key, &base);
        catalog.insert_table_with_key(
            &key,
            GeneratedTable {
                name: catalog.display_name(&key, &base),
                generated: [extra.column.to_ascii_lowercase()].into_iter().collect(),
                column_order: None,
            },
        );
    }
    catalog
}

pub(super) fn pending_generated_from_tables(tables: &LiveTables<'_>) -> GeneratedTableColumns {
    let mut catalog = empty_catalog_for_tables(tables);
    for (key, table) in tables.iter() {
        let generated = table
            .columns
            .iter()
            .filter(|column| column.generated_after_guard == Some(true))
            .map(|column| column.name.to_string())
            .chain(
                table
                    .unreplayed_drops
                    .iter()
                    .filter(|(_, pending)| **pending)
                    .map(|(&name, _)| name.to_owned()),
            )
            .collect::<std::collections::BTreeSet<_>>();
        if generated.is_empty() {
            continue;
        }
        catalog.insert_table_with_key(
            key,
            GeneratedTable {
                name: catalog.display_name(key, table.name),
                generated,
                column_order: None,
            },
        );
    }
    catalog
}

mod trigger;
pub(super) use trigger::trigger_catalog_from_tables;

pub(super) fn stale_trigger_findings(
    tables: &LiveTables<'_>,
    columns: &[String],
    emit: &mut impl FnMut(&str, usize, String, Option<String>, Option<String>),
) {
    columns
        .iter()
        .enumerate()
        .filter(|(_, column)| !schema_has_column(tables, column))
        .for_each(|(index, column)| {
            emit("triggerMaintainedColumns",index,
                format!(
                    "stale triggerMaintainedColumns entry: `{column}` matches no column in schema SQL"
                ),
                Some(column.clone()),
                Some(column.clone()),
            )
        });
}

fn schema_has_column(tables: &LiveTables<'_>, name: &str) -> bool {
    tables.values().any(|table| {
        table
            .columns
            .iter()
            .any(|column| column.name.eq_ignore_ascii_case(name))
    })
}

pub(super) fn stale_extra_findings_from_tables(
    tables: &LiveTables<'_>,
    extras: &[ExtraGeneratedColumn],
    emit: &mut impl FnMut(&str, usize, String, Option<String>, Option<String>),
) {
    extras
        .iter()
        .enumerate()
        .filter(|(_, extra)| !extra.table.is_empty() && !extra.column.is_empty())
        .filter(|(_, extra)| {
            configured::relation(tables, &extra.table)
                .and_then(|key| tables.get(&key))
                .is_some_and(|table| {
                    table.columns.iter().any(|column| {
                        column.generated && column.name.eq_ignore_ascii_case(&extra.column)
                    })
                })
        })
        .for_each(|(index, extra)| {
            emit("extraGeneratedColumns",index,
                format!(
                    "stale extraGeneratedColumns entry: `{}.{}` is already a generated column in schema SQL",
                    extra.table, extra.column
                ),
                Some(format!("{}.{}", extra.table, extra.column)),
                Some(extra.column.clone()),
            )
        });
}

#[cfg(test)]
mod tests;

fn empty_catalog_for_tables(tables: &LiveTables<'_>) -> GeneratedTableColumns {
    let mut catalog = GeneratedTableColumns::default();
    for (key, table) in tables.iter() {
        let base = no_mistakes_postgres_sql::idents::relation_suffix_name(key);
        catalog.register_relation(key, &base);
        if !table.identity.ambient()
            && no_mistakes_postgres_sql::idents::relation_suffix_key(key) == key
        {
            catalog.restrict_to_bare_name(key);
        }
        if tables.preferred_by_bare(key) {
            catalog.prefer_relation(key, &base);
        }
    }
    for (key, _) in tables.iter().filter(|(_, table)| table.temporary) {
        let base = no_mistakes_postgres_sql::idents::relation_suffix_name(key);
        catalog.prefer_relation(key, &base);
    }
    catalog
}
