use super::catalog_schema::{relation_key, strip_database_prefix};
use crate::catalog::{decoded_parts, CatalogTrigger, SchemaCatalog, TriggerEvent, TriggerTiming};
use no_mistakes_postgres_sql::sql_names::normalize_table_name;
use no_mistakes_postgres_sql::statement_facts::{
    SqlTriggerEvent, SqlTriggerFact, SqlTriggerPeriod,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Project active baseline triggers from a complete `SchemaCatalog` on each
/// relation entry present in the catalog. Generated catalogs include
/// PostgreSQL's partition copies of parent row triggers; `InstalledTriggers`
/// deduplicates same-named row triggers across `partitionOf` chains and ends
/// descendant copies when a parent row trigger is dropped or replaced.
pub fn catalog_triggers(catalog: &SchemaCatalog) -> Vec<SqlTriggerFact> {
    let mut facts = Vec::new();
    for table in catalog.tables() {
        for trigger in &table.triggers {
            facts.push(to_trigger_fact(&table.name, trigger));
        }
    }
    facts
}

pub(super) fn partition_descendants(
    schema_catalog: Option<&SchemaCatalog>,
) -> crate::fx::FxHashMap<String, Vec<String>> {
    let Some(catalog) = schema_catalog else {
        return Default::default();
    };
    let mut children: crate::fx::FxHashMap<String, Vec<String>> = Default::default();
    for table in catalog.tables() {
        let Some(parent_ref) = table.partition_of.as_deref() else {
            continue;
        };
        let Some(parent) = catalog.proven_relation(parent_ref) else {
            continue;
        };
        children
            .entry(normalize_table_name(&parent.name))
            .or_default()
            .push(normalize_table_name(&table.name));
    }
    let parents: Vec<String> = children.keys().cloned().collect();
    let mut all_descendants: crate::fx::FxHashMap<String, Vec<String>> = Default::default();
    for parent in parents {
        let mut seen = BTreeSet::new();
        seen.insert(parent.clone());
        let mut stack = children.get(&parent).cloned().unwrap_or_default();
        let mut list = Vec::new();
        while let Some(child) = stack.pop() {
            if !seen.insert(child.clone()) {
                continue;
            }
            if let Some(grandchildren) = children.get(&child) {
                stack.extend(grandchildren.iter().cloned());
            }
            list.push(child);
        }
        list.sort();
        all_descendants.insert(parent, list);
    }
    all_descendants
}

pub(super) fn target_and_ancestor_keys(
    catalog_table: &str,
    fallback_table: &str,
    schema_catalog: Option<&SchemaCatalog>,
) -> Vec<(String, bool)> {
    if fallback_table.is_empty() {
        return Vec::new();
    }
    let first = relation_key(catalog_table, fallback_table, schema_catalog);
    let mut keys = vec![(first, true)];
    let Some(catalog) = schema_catalog else {
        return keys;
    };
    let raw = if catalog_table.is_empty() {
        fallback_table
    } else {
        catalog_table
    };
    let Some(effective) = strip_database_prefix(raw, catalog) else {
        return keys;
    };
    let Some(start) = catalog.proven_relation(&effective) else {
        return keys;
    };
    let mut visited = BTreeSet::new();
    visited.insert(start.name.clone());
    let mut current = start;
    while let Some(parent_ref) = current.partition_of.as_deref() {
        let Some(parent) = catalog.proven_relation(parent_ref) else {
            break;
        };
        if !visited.insert(parent.name.clone()) {
            break;
        }
        keys.push((normalize_table_name(&parent.name), false));
        current = parent;
    }
    keys
}

fn to_trigger_fact(table_name: &str, trigger: &CatalogTrigger) -> SqlTriggerFact {
    let bare_table = decoded_parts(table_name).pop().unwrap_or_default();
    let name = decoded_parts(&trigger.name)
        .pop()
        .unwrap_or_else(|| trigger.name.clone());
    SqlTriggerFact {
        table: bare_table,
        catalog_table: table_name.to_string(),
        function: trigger.function.clone(),
        period: match trigger.timing {
            TriggerTiming::Before => SqlTriggerPeriod::Before,
            TriggerTiming::After => SqlTriggerPeriod::After,
            TriggerTiming::InsteadOf => SqlTriggerPeriod::InsteadOf,
        },
        for_each_row: trigger.for_each_row,
        events: trigger
            .events
            .iter()
            .map(|event| match event {
                TriggerEvent::Insert => SqlTriggerEvent::Insert,
                TriggerEvent::Delete => SqlTriggerEvent::Delete,
                TriggerEvent::Truncate => SqlTriggerEvent::Truncate,
                TriggerEvent::Update => SqlTriggerEvent::Update {
                    columns: trigger.update_columns.clone(),
                },
            })
            .collect(),
        line: 1,
        column: 1,
        name,
        removed: false,
        source_path: PathBuf::new(),
    }
}

#[cfg(test)]
#[path = "catalog_triggers_tests.rs"]
mod tests;
