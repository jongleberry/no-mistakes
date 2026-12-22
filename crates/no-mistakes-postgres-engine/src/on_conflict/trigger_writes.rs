use super::catalog_schema::{relation_key, resolve_target, TargetSchema};
use super::catalog_triggers::target_and_ancestor_keys;
use super::Catalog;
use no_mistakes_postgres_sql::statement_facts::{SqlInsertFact, SqlTriggerEvent, SqlTriggerFact};
use std::path::Path;

pub(super) fn verify_trigger_target(
    insert: &SqlInsertFact,
    insert_path: &Path,
    catalog: &Catalog<'_>,
) -> Option<String> {
    let schema_catalog = catalog.schema_catalog?;
    match resolve_target(insert, insert_path, catalog.schema, schema_catalog) {
        TargetSchema::MissingTable(table) => Some(format!(
            "target table {table} is missing from schema facts; trigger replay safety cannot be proven"
        )),
        TargetSchema::Resolved {
            missing_partition_ancestor: Some(parent),
            ..
        } => Some(format!(
            "partition parent {parent} is missing from schema facts; trigger replay safety cannot be proven"
        )),
        _ => None,
    }
}

pub(super) fn same_target(
    trigger: &SqlTriggerFact,
    insert: &SqlInsertFact,
    catalog: &Catalog<'_>,
) -> bool {
    let Some(sc) = catalog.schema_catalog else {
        return trigger.table.eq_ignore_ascii_case(&insert.table);
    };
    let trigger_key = relation_key(&trigger.catalog_table, &trigger.table, Some(sc));
    target_and_ancestor_keys(&insert.catalog_table, &insert.table, Some(sc))
        .into_iter()
        .any(|(key, is_direct)| (is_direct || trigger.for_each_row) && key == trigger_key)
}

pub(super) fn matching_triggers<'a>(
    triggers: impl Iterator<Item = &'a SqlTriggerFact>,
    insert: &SqlInsertFact,
    catalog: &Catalog<'_>,
) -> Vec<&'a SqlTriggerFact> {
    let exact_case = catalog.schema_catalog.is_some();
    let mut seen_rows = crate::fx::FxHashSet::default();
    let mut out = Vec::new();
    for trigger in triggers {
        if !same_target(trigger, insert, catalog) {
            continue;
        }
        if trigger.for_each_row {
            let key = if exact_case {
                trigger.name.clone()
            } else {
                trigger.name.to_ascii_lowercase()
            };
            if !seen_rows.insert(key) {
                continue;
            }
        }
        out.push(trigger);
    }
    out
}

pub(super) fn written_columns(trigger: &SqlTriggerFact, catalog: &Catalog<'_>) -> Vec<String> {
    if let Some((_, columns)) = catalog
        .trigger_writes
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&trigger.function))
    {
        return columns.clone();
    }
    trigger
        .events
        .iter()
        .filter_map(|event| match event {
            SqlTriggerEvent::Update { columns } if !columns.is_empty() => Some(columns.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

pub(super) fn fires_insert(trigger: &SqlTriggerFact) -> bool {
    trigger
        .events
        .iter()
        .any(|event| matches!(event, SqlTriggerEvent::Insert))
}

pub(super) fn has_update_event(trigger: &SqlTriggerFact) -> bool {
    trigger
        .events
        .iter()
        .any(|event| matches!(event, SqlTriggerEvent::Update { .. }))
}

pub(super) fn fires_update(trigger: &SqlTriggerFact, assigned: &[String]) -> bool {
    trigger.events.iter().any(|event| match event {
        SqlTriggerEvent::Update { columns } if columns.is_empty() => true,
        SqlTriggerEvent::Update { columns } => columns.iter().any(|column| {
            assigned
                .iter()
                .any(|assigned| assigned.eq_ignore_ascii_case(column))
        }),
        _ => false,
    })
}
