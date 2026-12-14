use super::ExtraGeneratedColumn;
use crate::codebase::postgres::dml::{GeneratedTable, GeneratedTableColumns};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;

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
        let base = crate::codebase::postgres::idents::relation_suffix_name(&key);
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
    anchor: &ConfigAnchor,
) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    columns
        .iter()
        .enumerate()
        .filter(|(_, column)| !schema_has_column(tables, column))
        .map(|(index, column)| {
            anchor.emit(
                super::RULE_ID,
                anchor.option_item_line("triggerMaintainedColumns", index),
                format!(
                    "stale triggerMaintainedColumns entry: `{column}` matches no column in schema SQL"
                ),
                Some(column.clone()),
                Some(column.clone()),
            )
        })
        .collect()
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
    anchor: &ConfigAnchor,
) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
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
        .map(|(index, extra)| {
            anchor.emit(
                super::RULE_ID,
                anchor.option_item_line("extraGeneratedColumns", index),
                format!(
                    "stale extraGeneratedColumns entry: `{}.{}` is already a generated column in schema SQL",
                    extra.table, extra.column
                ),
                Some(format!("{}.{}", extra.table, extra.column)),
                Some(extra.column.clone()),
            )
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

fn empty_catalog_for_tables(tables: &LiveTables<'_>) -> GeneratedTableColumns {
    let mut catalog = GeneratedTableColumns::default();
    for (key, table) in tables.iter() {
        let base = crate::codebase::postgres::idents::relation_suffix_name(key);
        catalog.register_relation(key, &base);
        if !table.identity.ambient() && crate::codebase::postgres::idents::relation_suffix_key(key) == key
        {
            catalog.restrict_to_bare_name(key);
        }
        if table.identity.visible_by_bare {
            catalog.prefer_relation(key, &base);
        }
    }
    for (key, _) in tables.iter().filter(|(_, table)| table.temporary) {
        let base = crate::codebase::postgres::idents::relation_suffix_name(key);
        catalog.prefer_relation(key, &base);
    }
    catalog
}
